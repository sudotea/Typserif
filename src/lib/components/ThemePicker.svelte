<script lang="ts">
    import { themeStore, modePreferenceStore, type ModePreference } from '../ts/store';
    import { builtinThemeNames } from '#lib/ts/themes/builtin-palettes';
    import { customThemesStore, themeKey } from '#lib/ts/themes/custom';
    import Icon from '@iconify/svelte/dist/OfflineIcon.svelte';

    let { class: className = '' } = $props();

    const modes: { value: ModePreference; label: string; icon: string }[] = [
        { value: 'light', label: 'Light mode', icon: 'ph:sun' },
        { value: 'dark', label: 'Dark mode', icon: 'ph:moon' },
        { value: 'system', label: 'Follow system', icon: 'ph:desktop' }
    ];
</script>

<div class="flex items-center gap-2 {className}">
    <select
        bind:value={$themeStore}
        aria-label="Color theme"
        class="rounded-lg border border-[var(--color-line)] bg-[var(--color-surface)] px-2.5 py-1.5 text-xs font-medium text-[var(--color-ink)] focus:border-[var(--color-accent)] focus:outline-none"
    >
        <optgroup label="Built-in">
            {#each builtinThemeNames as name (name)}
                <option value={name}>{name}</option>
            {/each}
        </optgroup>
        {#if $customThemesStore.site.length > 0}
            <optgroup label="Site themes">
                {#each $customThemesStore.site as theme (theme.id)}
                    <option value={themeKey('site', theme.id)}>{theme.name}</option>
                {/each}
            </optgroup>
        {/if}
        {#if $customThemesStore.personal.length > 0}
            <optgroup label="Your themes">
                {#each $customThemesStore.personal as theme (theme.id)}
                    <option value={themeKey('personal', theme.id)}>{theme.name}</option>
                {/each}
            </optgroup>
        {/if}
    </select>

    <div class="flex rounded-lg bg-[var(--color-surface-sunken)] p-0.5 text-xs font-medium">
        {#each modes as mode (mode.value)}
            <button
                class="flex items-center rounded-md px-2.5 py-1.5 transition
                    {$modePreferenceStore === mode.value
                    ? 'bg-[var(--color-surface)] text-[var(--color-ink)] shadow-sm'
                    : 'text-[var(--color-ink-muted)] hover:text-[var(--color-ink)]'}"
                onclick={() => ($modePreferenceStore = mode.value)}
                aria-label={mode.label}
                aria-pressed={$modePreferenceStore === mode.value}
                title={mode.label}
            >
                <Icon icon={mode.icon} class="text-sm" />
            </button>
        {/each}
    </div>
</div>
