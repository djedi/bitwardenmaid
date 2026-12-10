use std::collections::{BTreeMap, HashMap, HashSet};

use chrono::{DateTime, Duration, Utc};
use url::Url;

use crate::models::{
    BulkFacetsResponse, BulkSearchQuery, DomainSummary, DuplicateGroup, DuplicatesResponse,
    EmailSummary, VaultItem,
};

pub fn extract_domain(raw: &str) -> Option<String> {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return None;
    }
    let candidate = if trimmed.contains("://") {
        trimmed.to_string()
    } else {
        format!("https://{}", trimmed)
    };

    let parsed = Url::parse(&candidate).ok()?;
    let host = parsed.host_str()?.to_lowercase();
    let host = host.strip_prefix("www.").unwrap_or(&host).to_string();
    if host.is_empty() {
        None
    } else {
        Some(host)
    }
}

/// Normalize domain for duplicate matching: strips common auth/login/www prefixes
/// (e.g. `accounts.spotify.com` -> `spotify.com`, `smile.amazon.com` -> `amazon.com`)
/// while preserving distinct app subdomains (e.g. `jira.corp.com` vs `wiki.corp.com`).
pub fn normalize_base_domain(domain: &str) -> String {
    let mut d = domain.trim().to_lowercase();

    // Keep IP addresses intact
    if d.chars().all(|c| c.is_ascii_digit() || c == '.') {
        return d;
    }

    let auth_prefixes = [
        "www.",
        "m.",
        "mobile.",
        "login.",
        "signin.",
        "accounts.",
        "account.",
        "secure.",
        "auth.",
        "id.",
        "my.",
        "smile.",
        "sso.",
    ];

    loop {
        let mut stripped = false;
        for prefix in auth_prefixes {
            if let Some(rest) = d.strip_prefix(prefix) {
                if rest.contains('.') {
                    d = rest.to_string();
                    stripped = true;
                    break;
                }
            }
        }
        if !stripped {
            break;
        }
    }

    d
}

fn score_keeper(item: &VaultItem) -> i64 {
    let mut score: i64 = 0;
    if item.totp.as_deref().is_some_and(|s| !s.trim().is_empty()) {
        score += 100;
    }
    if item.favorite {
        score += 40;
    }
    if item.notes.as_deref().is_some_and(|s| !s.trim().is_empty()) {
        score += 25;
    }
    if item
        .folder_name
        .as_deref()
        .is_some_and(|f| !f.to_lowercase().contains("lastpass") && !f.to_lowercase().contains("import"))
    {
        score += 15;
    }
    if let Some(pw) = &item.password {
        score += (pw.len().min(24)) as i64;
    }
    if let Some(rev) = &item.revision_date {
        if let Ok(dt) = DateTime::parse_from_rfc3339(rev) {
            // Newer revisions get higher score (scaled down to ~0..200)
            score += (dt.timestamp() / 86_400) / 100;
        }
    }
    score
}

pub fn find_duplicates(items: &[VaultItem]) -> DuplicatesResponse {
    // Only consider active login items (item_type == 1)
    let logins: Vec<&VaultItem> = items
        .iter()
        .filter(|i| i.item_type == 1 && i.deleted_date.is_none())
        .collect();

    let mut groups_map: BTreeMap<String, Vec<VaultItem>> = BTreeMap::new();

    for item in logins {
        let username_norm = item
            .username
            .as_deref()
            .unwrap_or("")
            .trim()
            .to_lowercase();
        let domain_norm = item
            .primary_domain
            .as_deref()
            .map(normalize_base_domain)
            .unwrap_or_else(|| item.name.trim().to_lowercase());

        if domain_norm.is_empty() && username_norm.is_empty() {
            continue;
        }

        let key = format!("{}|{}", domain_norm, username_norm);
        groups_map.entry(key).or_default().push(item.clone());
    }

    let mut groups: Vec<DuplicateGroup> = Vec::new();
    let mut total_redundant = 0usize;

    for (key, mut group_items) in groups_map {
        if group_items.len() < 2 {
            continue;
        }

        // Sort so the best keeper is first
        group_items.sort_by(|a, b| score_keeper(b).cmp(&score_keeper(a)));
        let recommended_keep_id = group_items[0].id.clone();

        // Determine if all passwords are identical ("exact") or differ ("same_account")
        let unique_passwords: HashSet<&str> = group_items
            .iter()
            .map(|i| i.password.as_deref().unwrap_or(""))
            .collect();
        let match_type = if unique_passwords.len() <= 1 {
            "exact".to_string()
        } else {
            "same_account".to_string()
        };

        let domain = group_items[0]
            .primary_domain
            .as_deref()
            .map(normalize_base_domain);
        let username = group_items[0].username.clone();
        let label = domain
            .clone()
            .unwrap_or_else(|| group_items[0].name.clone());

        total_redundant += group_items.len() - 1;

        groups.push(DuplicateGroup {
            key,
            match_type,
            label,
            domain,
            username,
            recommended_keep_id,
            items: group_items,
        });
    }

    // Sort groups: exact duplicates first, then largest groups first, then alphabetical
    groups.sort_by(|a, b| {
        let exact_ord = (b.match_type == "exact").cmp(&(a.match_type == "exact"));
        exact_ord
            .then_with(|| b.items.len().cmp(&a.items.len()))
            .then_with(|| a.label.cmp(&b.label))
    });

    let total_groups = groups.len();
    DuplicatesResponse {
        groups,
        total_groups,
        total_redundant_items: total_redundant,
    }
}

pub fn compute_bulk_facets(items: &[VaultItem]) -> BulkFacetsResponse {
    let mut email_counts: HashMap<String, Vec<&VaultItem>> = HashMap::new();
    let mut email_domain_counts: HashMap<String, usize> = HashMap::new();

    for item in items.iter().filter(|i| i.deleted_date.is_none()) {
        if let Some(user) = item.username.as_deref() {
            let trimmed = user.trim().to_lowercase();
            if trimmed.contains('@') && trimmed.contains('.') {
                email_counts.entry(trimmed.clone()).or_default().push(item);
                if let Some((_, domain)) = trimmed.split_once('@') {
                    *email_domain_counts.entry(domain.to_string()).or_insert(0) += 1;
                }
            }
        }
    }

    let mut emails: Vec<EmailSummary> = email_counts
        .into_iter()
        .map(|(email, list)| {
            let oldest_date = list
                .iter()
                .filter_map(|i| i.creation_date.as_deref().or(i.revision_date.as_deref()))
                .min()
                .map(|s| s.to_string());
            let mut sample_sites: Vec<String> = list
                .iter()
                .map(|i| i.name.clone())
                .take(4)
                .collect();
            sample_sites.dedup();
            EmailSummary {
                email,
                count: list.len(),
                oldest_date,
                sample_sites,
            }
        })
        .collect();

    emails.sort_by(|a, b| b.count.cmp(&a.count).then_with(|| a.email.cmp(&b.email)));

    let mut email_domains: Vec<DomainSummary> = email_domain_counts
        .into_iter()
        .map(|(domain, count)| DomainSummary { domain, count })
        .collect();
    email_domains.sort_by(|a, b| b.count.cmp(&a.count).then_with(|| a.domain.cmp(&b.domain)));

    BulkFacetsResponse {
        emails,
        email_domains,
        total_items: items.iter().filter(|i| i.deleted_date.is_none()).count(),
    }
}

pub fn filter_bulk_items(items: &[VaultItem], q: &BulkSearchQuery) -> Vec<VaultItem> {
    let email_q = q
        .email
        .as_deref()
        .map(|s| s.trim().to_lowercase())
        .filter(|s| !s.is_empty());
    let email_domain_q = q
        .email_domain
        .as_deref()
        .map(|s| s.trim().trim_start_matches('@').to_lowercase())
        .filter(|s| !s.is_empty());
    let site_domain_q = q
        .site_domain
        .as_deref()
        .map(|s| s.trim().to_lowercase())
        .filter(|s| !s.is_empty());
    let keyword_q = q
        .keyword
        .as_deref()
        .map(|s| s.trim().to_lowercase())
        .filter(|s| !s.is_empty());
    let cutoff = q
        .older_than_years
        .filter(|&y| y > 0)
        .map(|y| Utc::now() - Duration::days(y * 365));
    let no_url = q.no_url.unwrap_or(false);

    // If no filter is specified at all, return empty so user doesn't accidentally select entire vault
    if email_q.is_none()
        && email_domain_q.is_none()
        && site_domain_q.is_none()
        && keyword_q.is_none()
        && cutoff.is_none()
        && !no_url
    {
        return Vec::new();
    }

    let mut matched: Vec<VaultItem> = items
        .iter()
        .filter(|item| item.deleted_date.is_none())
        .filter(|item| {
            if let Some(ref eq) = email_q {
                let user = item.username.as_deref().unwrap_or("").trim().to_lowercase();
                if !user.contains(eq) {
                    return false;
                }
            }
            if let Some(ref edq) = email_domain_q {
                let user = item.username.as_deref().unwrap_or("").trim().to_lowercase();
                let matches_domain = user
                    .split_once('@')
                    .map(|(_, d)| d == edq || d.ends_with(&format!(".{}", edq)))
                    .unwrap_or(false);
                if !matches_domain {
                    return false;
                }
            }
            if let Some(ref sdq) = site_domain_q {
                let dom = item.primary_domain.as_deref().unwrap_or("").to_lowercase();
                let uri_match = item.uris.iter().any(|u| u.to_lowercase().contains(sdq));
                if !dom.contains(sdq) && !uri_match {
                    return false;
                }
            }
            if let Some(ref kw) = keyword_q {
                let in_name = item.name.to_lowercase().contains(kw);
                let in_user = item
                    .username
                    .as_deref()
                    .unwrap_or("")
                    .to_lowercase()
                    .contains(kw);
                let in_notes = item
                    .notes
                    .as_deref()
                    .unwrap_or("")
                    .to_lowercase()
                    .contains(kw);
                let in_folder = item
                    .folder_name
                    .as_deref()
                    .unwrap_or("")
                    .to_lowercase()
                    .contains(kw);
                let in_uri = item.uris.iter().any(|u| u.to_lowercase().contains(kw));
                if !(in_name || in_user || in_notes || in_folder || in_uri) {
                    return false;
                }
            }
            if let Some(cutoff_dt) = cutoff {
                let item_dt = item
                    .revision_date
                    .as_deref()
                    .or(item.creation_date.as_deref())
                    .and_then(|s| DateTime::parse_from_rfc3339(s).ok())
                    .map(|dt| dt.with_timezone(&Utc));
                match item_dt {
                    Some(dt) if dt < cutoff_dt => {}
                    _ => return false,
                }
            }
            if no_url && !item.uris.is_empty() {
                return false;
            }
            true
        })
        .cloned()
        .collect();

    matched.sort_by(|a, b| {
        let da = a.revision_date.as_deref().unwrap_or("");
        let db = b.revision_date.as_deref().unwrap_or("");
        da.cmp(db).then_with(|| a.name.cmp(&b.name))
    });

    matched
}
