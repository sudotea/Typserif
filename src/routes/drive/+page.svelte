<script lang="ts">
    import { brandingStore } from '#lib/ts/themes/branding';
    import { afterNavigate, goto } from '$app/navigation';
    import { onDestroy, onMount, untrack } from 'svelte';
    import { userStore } from '#lib/ts/account/auth';
    import Icon from '@iconify/svelte/dist/OfflineIcon.svelte';
    import Navbar from '#lib/components/drive/Navbar.svelte';
    import FilePreviewModal from '#lib/components/drive/FilePreviewModal.svelte';
    import DriveFilters from '#lib/components/drive/DriveFilters.svelte';
    import { driveViewModeStore } from '#lib/ts/store';
    import {
        defaultFilters,
        sortItems,
        type DriveCategory,
        type DriveEntry,
        type DriveFilters as DriveFilterState,
        type ViewMode
    } from '#lib/ts/drive/filters';
    import DriveSidebar from '#lib/components/drive/DriveSidebar.svelte';
    import DriveHeader from '#lib/components/drive/DriveHeader.svelte';
    import IncomingTransfers from '#lib/components/drive/IncomingTransfers.svelte';
    import DriveEmptyState from '#lib/components/drive/DriveEmptyState.svelte';
    import StarredView from '#lib/components/drive/stars/StarredView.svelte';
    import { fetchStarred, starKey, starredStore } from '#lib/ts/drive/stars';
    import { loadTags, tagPickerStore, tagsByItem } from '#lib/ts/drive/tags';
    import TagPickerModal from '#lib/components/drive/tags/TagPickerModal.svelte';
    import RecentItems from '#lib/components/drive/RecentItems.svelte';
    import { driveLocationUrl, fetchFolderPath, readDriveLocation, type DriveLocation, type DriveView, type FolderPath } from '#lib/ts/drive/folder-location';
    import { saveFolderColor } from '#lib/ts/drive/folder-colors';
    import { activeTeamStore, refreshTeams, teamsStore, type TeamSummary } from '#lib/ts/account/workspace';
    import { teamIcon } from '#lib/ts/account/team-icons';
    import { emptySearch, matchesItem, tokenValue, type DriveSearch } from '#lib/ts/drive/search';
    import ContentSearchResults from '#lib/components/drive/ContentSearchResults.svelte';
    import { latexEnabledStore, loadLatexPolicy } from '#lib/ts/preview/latex-policy';
    import { loadZipImportPolicy, zipImportEnabledStore } from '#lib/ts/drive/zip-import-policy';
    import DriveCreateDialogs from '#lib/components/drive/DriveCreateDialogs.svelte';
    import DriveItemDialogs from '#lib/components/drive/DriveItemDialogs.svelte';
    import DriveItems from '#lib/components/drive/DriveItems.svelte';
    import { DriveListing, SharedListing } from '#lib/ts/drive/listing.svelte';
    import { ItemDialogs } from '#lib/ts/drive/item-dialogs.svelte';
    import { moveDroppedItems } from '#lib/ts/drive/drop';
    import type { CreateDialog } from '#lib/ts/drive/create-requests';
    import DriveContextMenu from '#lib/components/drive/DriveContextMenu.svelte';
    import { driveCreateItems, driveImportItems } from '#lib/ts/drive/create-items';
    import { itemMenuGroups, workspaceMenuGroups, type DriveMenu, type MenuAction } from '#lib/ts/drive/context-menu';
    import DriveSelectionActions from '#lib/components/drive/DriveSelectionActions.svelte';
    import { DriveSelection, entryKey, selectionKey } from '#lib/ts/drive/selection.svelte';
    import { DragSelect } from '#lib/ts/drive/drag-select.svelte';
    import SelectionBox from '#lib/components/drive/SelectionBox.svelte';
    import { importWithPandoc, uploadToDrive } from '#lib/ts/drive/uploads';
    import { filePage, isMediaFile, type DriveFile } from '#lib/ts/drive/file-pages';
    import { duplicateItem, type DuplicateKind } from '#lib/ts/drive/duplicates';

    const listing = new DriveListing();
    const shared = new SharedListing();
    let currentFolderId = $state<string | null>(null);
    let folderPath = $state<{id: string, name: string}[]>([]);
    let createDialog = $state<CreateDialog | null>(null);
    let activeMenu = $state<string | null>(null);
    let dragOverBreadcrumbIndex = $state<number | null>(null);
    let fileInput = $state<HTMLInputElement | null>(null);
    let importFileInput = $state<HTMLInputElement | null>(null);
    let isImporting = $state(false);
    const itemDialogs = new ItemDialogs({ listing, reload: () => loadDocs(), closeMenu: () => (activeMenu = null) });

    function loadDocs() {
        return listing.load($activeTeamStore?.id ?? null, currentFolderId);
    }

    async function handleFileUpload(e: Event) {
        const target = e.target as HTMLInputElement;
        if (!target.files || target.files.length === 0) return;
        const chosenFiles = Array.from(target.files);
        target.value = '';
        const fontFamilies = await uploadToDrive(chosenFiles, currentFolderId, $latexEnabledStore);
        loadDocs();
        if (fontFamilies.length) alert(`${fontFamilies.join(', ')} ${fontFamilies.length === 1 ? 'was' : 'were'} added to your fonts instead of the drive. Manage them in Settings, Fonts.`);
    }

    async function duplicate(id: string, kind: DuplicateKind) {
        activeMenu = null;
        try {
            await duplicateItem(kind, id);
            await loadDocs();
        } catch (err) {
            alert((err as Error).message);
        }
    }

    function navigateToFolder(folder: {id: string, name: string, effective_role?: string}) {
        search = emptySearch();
        if (inSharedDrive) {
            sharedFolderRole = folder.effective_role ?? 'viewer';
            folderPath = [];
        }
        view = 'drive';
        folderPath = [...folderPath, { id: folder.id, name: folder.name }];
        currentFolderId = folder.id;
        updateAddress();
        loadDocs();
    }

    function goHome() {
        sharedFolderRole = null;
        navigateToBreadcrumb(-1);
    }

    function navigateToBreadcrumb(index: number) {
        search = emptySearch();
        if (index === -1 && sharedFolderRole) {
            enterSharedDrive();
            return;
        }
        view = 'drive';
        if (index === -1) {
            folderPath = [];
            currentFolderId = null;
        } else {
            folderPath = folderPath.slice(0, index + 1);
            currentFolderId = folderPath[folderPath.length - 1].id;
        }
        updateAddress();
        loadDocs();
    }

    let shownAddress: string | null = null;
    let openingLocation = false;
    let teamsRequest: Promise<TeamSummary[]> | null = null;

    function updateAddress() {
        const address = driveLocationUrl({ view, folderId: currentFolderId, ownerId: null });
        if (address === shownAddress) return;
        shownAddress = address;
        goto(address, { replace: openingLocation, reset: false });
    }

    function showFolderPath(path: FolderPath) {
        const team = $teamsStore.find((candidate) => candidate.id === path.owner_id) ?? null;
        activeTeamStore.set(team);
        sharedFolderRole = team || path.owner_id === $userStore?.id ? null : path.effective_role;
        folderPath = path.folders;
        navigateToBreadcrumb(path.folders.length - 1);
    }

    function openOwnerRoot(ownerId: string | null) {
        const team = $teamsStore.find((candidate) => candidate.id === ownerId) ?? null;
        if (ownerId && !team && ownerId !== $userStore?.id) {
            activeTeamStore.set(null);
            enterSharedDrive();
            return;
        }
        if (ownerId) activeTeamStore.set(team);
        goHome();
    }

    async function openFolderOrRoot({ folderId, ownerId }: DriveLocation) {
        const address = shownAddress;
        listing.loading = true;
        view = 'drive';
        teamsRequest ??= refreshTeams();
        if (folderId || ownerId || $activeTeamStore) await teamsRequest;
        const path = folderId ? await fetchFolderPath(folderId) : null;
        if (address !== shownAddress) return;
        openingLocation = true;
        if (path?.folders.length) showFolderPath(path);
        else openOwnerRoot(ownerId);
        openingLocation = false;
    }

    function openNamedView(name: DriveView) {
        activeTeamStore.set(null);
        if (name === 'shared') enterSharedDrive();
        else if (name === 'starred') enterStarred();
        else enterRecent();
    }

    afterNavigate(({ to }) => {
        if (!to || !$userStore) return;
        const location = readDriveLocation(to.url);
        const address = driveLocationUrl(location);
        if (address === shownAddress) return;
        shownAddress = address;
        if (location.view === 'drive') openFolderOrRoot(location);
        else openNamedView(location.view);
    });

    async function changeFolderColor(folder: any, color: string | null) {
        try {
            listing.setFolderColor(folder.id, await saveFolderColor(folder.id, color));
        } catch (err) {
            alert((err as Error).message);
        }
    }

    function openDriveFile(file: DriveFile) {
        const url = filePage(file);
        if (url) goto(url);
        else if (isMediaFile(file)) previewFileId = file.id;
    }

    async function handleImportUpload(e: Event) {
        const target = e.target as HTMLInputElement;
        if (!target.files || target.files.length === 0) return;
        isImporting = true;
        try {
            goto(`/doc/${await importWithPandoc(target.files[0], currentFolderId)}`);
        } catch (err) {
            console.error(err);
            alert((err as Error).message);
        } finally {
            isImporting = false;
            target.value = '';
        }
    }

    onMount(() => {
        loadTags();
        loadLatexPolicy();
        loadZipImportPolicy();
        if (!$userStore) {
            goto('/login');
            return;
        }

        fetchStarred();
    });

    function handleWindowClick(e: MouseEvent) {
        const target = e.target as HTMLElement;
        if (!target.closest('.action-menu-container')) {
            activeMenu = null;
        }
    }

    let view = $state<DriveView>('drive');
    let inSharedDrive = $derived(view === 'shared');
    let inStarred = $derived(view === 'starred');
    let inRecent = $derived(view === 'recent');
    let sharedFolderRole = $state<string | null>(null);
    let browsingSharedFolder = $derived(sharedFolderRole !== null);
    let inOwnDrive = $derived(view === 'drive' && !browsingSharedFolder);

    let search = $state<DriveSearch>(emptySearch());
    let previewFileId = $state<string | null>(null);

    let contentSearchText = $derived(tokenValue(search, 'doc'));

    let filters = $state<DriveFilterState>({ ...defaultFilters });
    let viewMode = $state<ViewMode>($driveViewModeStore);

    $effect(() => {
        driveViewModeStore.set(viewMode);
    });

    function visibleItems(items: any[], category: DriveCategory) {
        return sortItems(items.filter((item) => matchesItem(search, item, category, $starredStore, $tagsByItem)), filters);
    }

    function sortedEntries(groups: [any[], DriveCategory][]): DriveEntry[] {
        const entries = groups.flatMap(([items, category]) => items.map((item) => ({ category, item })));
        return sortItems(entries, filters, (entry) => entry.item);
    }

    let visibleFolders = $derived(visibleItems(listing.folders, 'folder'));
    let visibleProjects = $derived(visibleItems(listing.projects, 'project'));
    let visibleDocuments = $derived(visibleItems(listing.documents, 'document'));
    let visibleFiles = $derived(visibleItems(listing.files, 'file'));

    let previewableFiles = $derived(visibleFiles.filter(isMediaFile));
    let visibleSharedFolders = $derived(visibleItems(shared.folders, 'folder'));
    let visibleSharedDocs = $derived(visibleItems(shared.documents, 'document'));
    let visibleSharedProjects = $derived(visibleItems(shared.projects, 'project'));

    let listEntries = $derived(
        inSharedDrive
            ? [...sortedEntries([[visibleSharedFolders, 'folder'], [visibleSharedProjects, 'project']]), ...sortedEntries([[visibleSharedDocs, 'document']])]
            : [
                  ...sortedEntries([[visibleFolders, 'folder'], [visibleProjects, 'project']]),
                  ...sortedEntries([[visibleDocuments, 'document'], [visibleFiles, 'file']])
              ]
    );

    let visibleItemCount = $derived(
        inSharedDrive
            ? visibleSharedFolders.length + visibleSharedDocs.length + visibleSharedProjects.length
            : visibleFolders.length + visibleProjects.length + visibleDocuments.length + visibleFiles.length
    );

    let workspaceName = $derived($activeTeamStore?.name ?? 'Home');
    let canChangeWorkspace = $derived($activeTeamStore?.role !== 'viewer');
    let ownDriveReadOnly = $derived(browsingSharedFolder || !canChangeWorkspace);

    function canShareItem(item: { effective_role?: string | null }) {
        const editingRoles = ['owner', 'editor'];
        if (inSharedDrive) return editingRoles.includes(item.effective_role ?? '');
        if (browsingSharedFolder) return editingRoles.includes(sharedFolderRole ?? '');
        return canChangeWorkspace;
    }
    let headerTitle = $derived(inStarred ? 'Starred' : inRecent ? 'Recents' : inSharedDrive ? 'Shared with me' : (folderPath.at(-1)?.name ?? workspaceName));

    function enterView(name: DriveView) {
        search = emptySearch();
        view = name;
        sharedFolderRole = null;
        folderPath = [];
        currentFolderId = null;
        updateAddress();
    }

    function enterSharedDrive() {
        enterView('shared');
        shared.load();
    }

    const enterStarred = () => enterView('starred');
    const enterRecent = () => enterView('recent');

    const selection = new DriveSelection();
    const dragSelect = new DragSelect(selection, () => (activeMenu = null));
    onDestroy(dragSelect.stop);

    let selectionEnabled = $derived(inOwnDrive && canChangeWorkspace && contentSearchText === null);
    let orderedEntries = $derived<DriveEntry[]>(
        viewMode === 'list'
            ? listEntries
            : [
                  ...visibleFolders.map((item) => ({ category: 'folder' as const, item })),
                  ...visibleProjects.map((item) => ({ category: 'project' as const, item })),
                  ...visibleDocuments.map((item) => ({ category: 'document' as const, item })),
                  ...visibleFiles.map((item) => ({ category: 'file' as const, item }))
              ]
    );
    let selectedEntries = $derived(orderedEntries.filter((entry) => selection.has(entryKey(entry))));

    $effect(() => {
        currentFolderId;
        view;
        $activeTeamStore;
        untrack(() => {
            dragSelect.stop();
            selection.clear();
        });
    });

    $effect(() => {
        const available = new Set(selectionEnabled ? orderedEntries.map(entryKey) : []);
        untrack(() => selection.retain(available));
    });

    function selectionFor(category: DriveCategory, item: any) {
        if (!selectionEnabled) return undefined;
        return selection.itemSelection(selectionKey(category, item.id), () => orderedEntries.map(entryKey));
    }

    function handleSelectionKeys(e: KeyboardEvent) {
        if (!selectionEnabled || document.querySelector('[role="dialog"]')) return;
        if ((e.target as HTMLElement).closest('input, textarea, select, [contenteditable="true"]')) return;
        if (e.key === 'Escape') selection.clear();
        if ((e.ctrlKey || e.metaKey) && e.key.toLowerCase() === 'a') {
            e.preventDefault();
            selection.selectAll(orderedEntries.map(entryKey));
        }
    }

    function startDragSelect(e: PointerEvent) {
        if (selectionEnabled) dragSelect.press(e, e.currentTarget as HTMLElement);
    }

    function clearSelectionOnBackground(e: MouseEvent) {
        if (selection.active && !(e.target as HTMLElement).closest('[data-drive-item], [data-keep-selection], button, a, input, select')) {
            selection.clear();
        }
    }

    let canCreate = $derived(inOwnDrive && canChangeWorkspace);
    let createItems = $derived(
        driveCreateItems({
            latexEnabled: $latexEnabledStore,
            onNewDocument: () => (createDialog = { kind: 'document', language: 'typst' }),
            onNewLatexDocument: () => (createDialog = { kind: 'document', language: 'latex' }),
            onNewProject: () => (createDialog = { kind: 'project', language: 'typst' }),
            onNewDrawing: () => (createDialog = { kind: 'drawing' }),
            onNewMarkdown: () => (createDialog = { kind: 'markdown' }),
            onNewFromTemplate: () => goto(currentFolderId ? `/drive/new?folder=${encodeURIComponent(currentFolderId)}` : '/drive/new'),
            onNewFolder: () => (createDialog = { kind: 'folder' })
        })
    );
    let importItems = $derived(
        driveImportItems({
            zipEnabled: $zipImportEnabledStore,
            isImporting,
            onUploadFiles: () => fileInput?.click(),
            onImport: () => importFileInput?.click(),
            onImportDocument: () => (createDialog = { kind: 'import-document' }),
            onImportZip: () => (createDialog = { kind: 'import-zip' }),
            onImportGit: () => (createDialog = { kind: 'import-git' })
        })
    );
    let contextMenu = $state<DriveMenu | null>(null);

    function viewActions(): MenuAction[] {
        const actions: MenuAction[] = [{ label: 'Refresh', icon: 'mdi:refresh', run: () => (inSharedDrive ? shared.load() : loadDocs()) }];
        if (selectionEnabled && orderedEntries.length > 0) {
            actions.unshift({ label: 'Select all', icon: 'mdi:select-all', run: () => selection.selectAll(orderedEntries.map(entryKey)) });
        }
        return actions;
    }

    function menuGroupsFor(entry: DriveEntry) {
        const { category, item } = entry;
        return itemMenuGroups(entry, {
            readOnly: inSharedDrive || ownDriveReadOnly,
            canShare: canShareItem(item),
            starred: (category === 'document' || category === 'project') && $starredStore.has(starKey(category, item.id)),
            openFolder: navigateToFolder,
            openPage: (url) => goto(url),
            openPreview: openDriveFile,
            showInfo: itemDialogs.showInfo,
            share: itemDialogs.share,
            rename: itemDialogs.startRename,
            duplicate,
            turnIntoProject: itemDialogs.startConvert,
            remove: itemDialogs.startDelete
        });
    }

    function openContextMenu(e: MouseEvent) {
        const pressed = e.target as HTMLElement;
        if (inStarred || inRecent || pressed.closest('a, input, select, textarea, .action-menu-container [role="menu"]')) return;
        const card = pressed.closest<HTMLElement>('[data-drive-item]');
        const entry = card ? listEntries.find((candidate) => entryKey(candidate) === card.dataset.driveItem) : undefined;
        if (card && !entry) return;

        e.preventDefault();
        activeMenu = null;
        const groups = entry ? menuGroupsFor(entry) : workspaceMenuGroups({ canCreate, createItems, upload: () => fileInput?.click(), viewActions: viewActions() });
        const folder = entry?.category === 'folder' && !inSharedDrive && !ownDriveReadOnly ? entry.item : null;
        contextMenu = { x: e.clientX, y: e.clientY, groups, folder };
    }

    function moveDropped(event: DragEvent, targetFolderId: string | null) {
        event.preventDefault();
        dragOverBreadcrumbIndex = null;
        moveDroppedItems(event, { selection, selectedEntries, currentFolderId, targetFolderId, reload: loadDocs });
    }
</script>

<svelte:head>
	<title>Drive - {$brandingStore.site_name}</title>
	<meta name="description" content="Manage your Typst documents, projects and folders." />
</svelte:head>

<svelte:window onclick={handleWindowClick} onkeydown={handleSelectionKeys} />

<div class="h-screen flex flex-col">
    <Navbar bind:search showSearch />

    <div class="flex flex-1 min-h-0">
        <DriveSidebar
            activeView={browsingSharedFolder ? 'shared' : view}
            onMyDrive={goHome}
            onShared={enterSharedDrive}
            onStarred={enterStarred}
            onRecent={enterRecent}
        />
        <input type="file" bind:this={fileInput} multiple onchange={handleFileUpload} class="hidden" />
        <input type="file" bind:this={importFileInput} accept=".docx,.tex,.md,.html" onchange={handleImportUpload} class="hidden" />

        <main class="relative flex-1 min-w-0 overflow-y-auto px-6 lg:px-10 py-6 {selection.active ? 'pb-24' : ''} {dragSelect.box ? 'select-none' : ''}" onclick={clearSelectionOnBackground} oncontextmenu={openContextMenu} onpointerdown={startDragSelect} role="presentation">
            {#if dragSelect.box}
                <SelectionBox box={dragSelect.box} />
            {/if}
            <DriveHeader
                title={headerTitle}
                {folderPath}
                showActions={canCreate}
                showPath={browsingSharedFolder}
                rootLabel={browsingSharedFolder ? 'Shared with me' : workspaceName}
                rootIcon={browsingSharedFolder ? 'mdi:account-multiple-outline' : $activeTeamStore ? teamIcon($activeTeamStore.icon) : 'mdi:home-outline'}
                {createItems}
                {importItems}
                {dragOverBreadcrumbIndex}
                onNavigate={navigateToBreadcrumb}
                onDropOnCrumb={moveDropped}
                onDragOverCrumb={(index) => dragOverBreadcrumbIndex = index}
                onUpload={() => fileInput?.click()}
                controls={contentSearchText === null && !inRecent ? driveControls : undefined}
            />

            {#snippet driveControls()}
                <DriveFilters bind:filters bind:viewMode />
            {/snippet}

            <IncomingTransfers onAccepted={() => (inSharedDrive ? shared.load() : loadDocs())} />

            {#if contentSearchText !== null}
                <ContentSearchResults {search} text={contentSearchText} />
            {:else if inRecent}
                <RecentItems {search} />
            {:else if inStarred}
                <StarredView
                    {search}
                    {filters}
                    {viewMode}
                    {activeMenu}
                    setActiveMenu={(id) => activeMenu = id}
                    openInfo={itemDialogs.showInfo}
                />
            {:else if inSharedDrive}
                {#if shared.loading}
                    <div class="min-h-[45vh] flex items-center justify-center text-[var(--color-ink-muted)]">
                        <Icon icon="mdi:loading" class="text-3xl animate-spin" />
                    </div>
                {:else if shared.empty}
                    <DriveEmptyState icon="mdi:account-multiple-outline" heading="Nothing shared yet" message="Folders, documents and projects other people share with you will appear here." />
                {:else if visibleItemCount === 0}
                    <DriveEmptyState icon="mdi:magnify-remove-outline" heading="No matches" message="Nothing here matches your search." />
                {:else}
                    <DriveItems
                        {viewMode}
                        entries={listEntries}
                        folders={visibleSharedFolders}
                        projects={visibleSharedProjects}
                        documents={visibleSharedDocs}
                        readOnly
                        dialogs={itemDialogs}
                        bind:activeMenu
                        canShare={canShareItem}
                        openFolder={navigateToFolder}
                        openPreview={openDriveFile}
                        {moveDropped}
                        {duplicate}
                        {changeFolderColor}
                        replaceFile={listing.replaceFile}
                        {selectionFor}
                    />
                {/if}

            {:else if listing.loading}
                <div class="min-h-[45vh] flex items-center justify-center text-[var(--color-ink-muted)]">
                    <Icon icon="mdi:loading" class="text-3xl animate-spin" />
                </div>
            {:else if listing.empty}
                <DriveEmptyState
                    icon={currentFolderId === null ? 'mdi:text-box-plus-outline' : 'mdi:folder-open-outline'}
                    heading={currentFolderId === null ? 'Start your first document' : 'This folder is empty'}
                    message={browsingSharedFolder ? 'Nothing has been added to this shared folder yet.' : 'Create a document, project or folder, or upload images and fonts to use in your Typst files.'}
                />
            {:else if visibleItemCount === 0}
                <DriveEmptyState icon="mdi:magnify-remove-outline" heading="No matches" message="Nothing in this folder matches your search." />
            {:else}
                <DriveItems
                    {viewMode}
                    entries={listEntries}
                    folders={visibleFolders}
                    projects={visibleProjects}
                    documents={visibleDocuments}
                    files={visibleFiles}
                    readOnly={ownDriveReadOnly}
                    dialogs={itemDialogs}
                    bind:activeMenu
                    canShare={canShareItem}
                    openFolder={navigateToFolder}
                    openPreview={openDriveFile}
                    {moveDropped}
                    {duplicate}
                    {changeFolderColor}
                    replaceFile={listing.replaceFile}
                    {selectionFor}
                />
            {/if}
        </main>
    </div>
</div>

{#if contextMenu}
    {#key contextMenu}
        <DriveContextMenu menu={contextMenu} onFolderColor={changeFolderColor} onClose={() => (contextMenu = null)} />
    {/key}
{/if}

{#if selectionEnabled}
    <DriveSelectionActions {selection} entries={selectedEntries} rootLabel={workspaceName} {currentFolderId} onchanged={loadDocs} />
{/if}

<DriveItemDialogs dialogs={itemDialogs} />
<DriveCreateDialogs bind:dialog={createDialog} folderId={currentFolderId} onchanged={loadDocs} />

{#if $tagPickerStore}
    <TagPickerModal target={$tagPickerStore} />
{/if}

{#if previewFileId}
    <FilePreviewModal files={previewableFiles} startFileId={previewFileId} onClose={() => previewFileId = null} />
{/if}
