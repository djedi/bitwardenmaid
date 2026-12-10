<script lang="ts">
  import { AlertTriangle } from 'lucide-svelte';

  interface Props {
    open: boolean;
    title: string;
    message: string;
    confirmLabel?: string;
    cancelLabel?: string;
    danger?: boolean;
    onConfirm: () => void;
    onCancel: () => void;
  }

  let {
    open,
    title,
    message,
    confirmLabel = 'Confirm',
    cancelLabel = 'Cancel',
    danger = true,
    onConfirm,
    onCancel,
  }: Props = $props();

  let dialogEl: HTMLDialogElement | undefined = $state();

  $effect(() => {
    if (!dialogEl) return;
    if (open && !dialogEl.open) {
      dialogEl.showModal();
    } else if (!open && dialogEl.open) {
      dialogEl.close();
    }
  });

  function handleClose() {
    if (!dialogEl) return;
    const val = dialogEl.returnValue;
    dialogEl.returnValue = '';
    if (val === 'confirm') {
      onConfirm();
    } else {
      onCancel();
    }
  }
</script>

<dialog
  bind:this={dialogEl}
  aria-labelledby="confirm-dialog-title"
  onclose={handleClose}
>
  <div class="dialog-body">
    <div class="dialog-head">
      <div class="icon-wrap" class:danger>
        <AlertTriangle size={22} />
      </div>
      <h1 id="confirm-dialog-title">{title}</h1>
    </div>
    <p class="dialog-msg">{message}</p>
    <form method="dialog" class="dialog-actions">
      <!-- Safe action gets autofocus per destructive dialog guidance -->
      <!-- svelte-ignore a11y_autofocus -->
      <button type="submit" value="cancel" class="btn btn-secondary" autofocus>
        {cancelLabel}
      </button>
      <button
        type="submit"
        value="confirm"
        class={danger ? 'btn btn-danger' : 'btn btn-primary'}
      >
        {confirmLabel}
      </button>
    </form>
  </div>
</dialog>

<style>
  .dialog-body {
    padding: 1.5rem;
    display: flex;
    flex-direction: column;
    gap: 1rem;
  }

  .dialog-head {
    display: flex;
    align-items: center;
    gap: 0.75rem;
  }

  .dialog-head h1 {
    font-size: 1.18rem;
    font-weight: 700;
  }

  .icon-wrap {
    width: 40px;
    height: 40px;
    border-radius: 12px;
    display: grid;
    place-items: center;
    background: var(--brand-soft);
    color: var(--brand);
    flex-shrink: 0;
  }

  .icon-wrap.danger {
    background: var(--danger-soft);
    color: var(--danger);
  }

  .dialog-msg {
    color: var(--ink-muted);
    font-size: 0.94rem;
    line-height: 1.55;
  }

  .dialog-actions {
    display: flex;
    justify-content: flex-end;
    gap: 0.65rem;
    margin-top: 0.35rem;
  }
</style>
