<script lang="ts">
    import ConfirmModal from '#lib/components/ConfirmModal.svelte';
    import PromptModal from '#lib/components/PromptModal.svelte';
    import ShareModal from '#lib/components/ShareModal.svelte';
    import InfoModal from './InfoModal.svelte';
    import type { DriveCategory } from '#lib/ts/drive/filters';
    import type { ItemDialogs } from '#lib/ts/drive/item-dialogs.svelte';
    import { deletionNotice, trashRetentionStore } from '#lib/ts/drive/trash';

    let { dialogs }: { dialogs: ItemDialogs } = $props();

    const contentsNotice: Record<DriveCategory, string> = {
        folder: 'Every subfolder, document, project and file inside it will also be deleted. ',
        project: 'All of its files will also be deleted. ',
        document: '',
        file: ''
    };
</script>

{#if dialogs.sharing}
    {@const { id, kind, drawing } = dialogs.sharing}
    <ShareModal itemId={id} {kind} {drawing} onClose={() => (dialogs.sharing = null)} />
{/if}

{#if dialogs.deleting}
    {@const item = dialogs.deleting}
    <ConfirmModal
        title={`Delete ${item.type}`}
        message={`Are you sure you want to delete '${item.name}'? ${contentsNotice[item.type]}${deletionNotice($trashRetentionStore)}`}
        confirmLabel="Delete"
        onconfirm={() => dialogs.remove(item)}
        onclose={() => (dialogs.deleting = null)}
    />
{/if}

{#if dialogs.converting}
    {@const folder = dialogs.converting}
    <ConfirmModal
        title="Turn into a project"
        message={`The files in '${folder.name}' are copied to a new project and the folder goes to the trash. Comments, version history and public links are not copied.`}
        confirmLabel="Turn into a project"
        onconfirm={() => dialogs.convert(folder.id)}
        onclose={() => (dialogs.converting = null)}
    />
{/if}

{#if dialogs.info}
    <InfoModal selectedInfo={dialogs.info} onClose={() => (dialogs.info = null)} />
{/if}

{#if dialogs.renaming}
    <PromptModal
        title="Rename"
        label="New name"
        icon="ph:pencil-simple"
        value={dialogs.renaming.name}
        confirmLabel="Save"
        onsubmit={(name) => dialogs.rename(name)}
        onclose={() => (dialogs.renaming = null)}
    />
{/if}
