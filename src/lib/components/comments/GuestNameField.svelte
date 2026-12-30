<script lang="ts">
    import { guestNameStore, MAX_GUEST_NAME_LENGTH } from '#lib/ts/review/guest';
</script>

<div class="border-t border-[var(--theme-border)] px-4 pt-3">
    <label class="block text-xs text-[var(--color-ink-muted)]">
        Your name (optional)
        <input
            type="text"
            bind:value={$guestNameStore}
            maxlength={MAX_GUEST_NAME_LENGTH}
            placeholder="Anonymous"
            autocomplete="name"
            class="mt-1 w-full rounded-lg border border-[var(--color-line)] bg-[var(--color-surface)] px-3 py-1.5 text-sm text-[var(--color-ink)] placeholder:text-[var(--color-ink-muted)] focus:border-[var(--color-accent)] focus:outline-none"
        />
    </label>
    <p class="mb-3 mt-1 text-[11px] text-[var(--color-ink-muted)]">Shown with your comments and suggestions. Everyone who can comment here sees them.</p>
</div>
