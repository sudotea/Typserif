<script lang="ts">
    import DriveGridView from './DriveGridView.svelte';
    import DriveListView from './DriveListView.svelte';
    import type { DuplicateKind } from '#lib/ts/drive/duplicates';
    import type { DriveCategory, DriveEntry, ViewMode } from '#lib/ts/drive/filters';
    import type { ItemDialogs } from '#lib/ts/drive/item-dialogs.svelte';
    import type { ItemSelection } from '#lib/ts/drive/selection.svelte';

    interface Props {
        viewMode: ViewMode;
        entries: DriveEntry[];
        folders: any[];
        projects: any[];
        documents: any[];
        files?: any[];
        readOnly: boolean;
        dialogs: ItemDialogs;
        activeMenu: string | null;
        canShare: (item: any) => boolean;
        openFolder: (folder: any) => void;
        openPreview: (file: any) => void;
        moveDropped: (event: DragEvent, folderId: string | null) => void;
        duplicate: (id: string, kind: DuplicateKind) => void;
        changeFolderColor: (folder: any, color: string | null) => void;
        replaceFile: (file: any) => void;
        selectionFor: (category: DriveCategory, item: any) => ItemSelection | undefined;
    }

    let {
        viewMode,
        entries,
        folders,
        projects,
        documents,
        files = [],
        readOnly,
        dialogs,
        activeMenu = $bindable(),
        canShare,
        openFolder,
        openPreview,
        moveDropped,
        duplicate,
        changeFolderColor,
        replaceFile,
        selectionFor
    }: Props = $props();

    let dragOverFolderId = $state<string | null>(null);

    function handleDrop(event: DragEvent, folderId: string | null) {
        dragOverFolderId = null;
        moveDropped(event, folderId);
    }
</script>

{#if viewMode === 'list'}
    <DriveListView
        {entries}
        {readOnly}
        {canShare}
        {dragOverFolderId}
        setDragOverFolderId={(id) => (dragOverFolderId = id)}
        navigateToFolder={openFolder}
        {handleDrop}
        {openPreview}
        onRename={dialogs.startRename}
        onTurnIntoProject={dialogs.startConvert}
        onDelete={(id, name, type) => dialogs.startDelete(id, type, name)}
        onShare={dialogs.share}
        onInfo={dialogs.showInfo}
        onDuplicate={readOnly ? undefined : duplicate}
        onReplaced={replaceFile}
        selectionFor={(entry) => selectionFor(entry.category, entry.item)}
    />
{:else}
    <DriveGridView
        {folders}
        {projects}
        {documents}
        {files}
        {readOnly}
        {canShare}
        {dragOverFolderId}
        setDragOverFolderId={(id) => (dragOverFolderId = id)}
        {activeMenu}
        setActiveMenu={(id) => (activeMenu = id)}
        navigateToFolder={openFolder}
        {handleDrop}
        openInfo={dialogs.showInfo}
        openRename={dialogs.startRename}
        turnIntoProject={dialogs.startConvert}
        openDelete={dialogs.startDelete}
        shareItem={dialogs.share}
        {duplicate}
        {changeFolderColor}
        {replaceFile}
        {openPreview}
        {selectionFor}
    />
{/if}
