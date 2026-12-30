import { exportFormatsFor, exportSavedItem, formatName } from '#lib/ts/preview/typst-api';
import type { NewItem } from './create-items';
import { downloadFile, downloadFolder, downloadProject } from './downloads';
import { filePage } from './file-pages';
import { fileType, itemName, type DriveCategory, type DriveEntry } from './filters';
import { fileDataUrl } from './item-info';
import { setStarred } from './stars';
import { tagPickerStore } from './tags';

export type MenuAction = {
    label: string;
    icon: string;
    color?: string;
    danger?: boolean;
    run: () => void;
};

export type MenuGroup = { title?: string; icon?: string; actions: MenuAction[] };

export type DriveMenu = {
    x: number;
    y: number;
    groups: MenuGroup[];
    folder: any | null;
};

export type ItemMenuOptions = {
    readOnly: boolean;
    canShare: boolean;
    starred: boolean;
    openFolder: (folder: any) => void;
    openPage: (url: string) => void;
    openPreview: (file: any) => void;
    showInfo: (item: any, category: DriveCategory) => void;
    share: (item: any, kind: 'document' | 'project' | 'folder') => void;
    rename: (id: string, name: string, category: DriveCategory) => void;
    duplicate: (id: string, kind: 'document' | 'project') => void;
    turnIntoProject: (id: string, name: string) => void;
    remove: (id: string, category: DriveCategory, name: string) => void;
};

function pageUrl({ category, item }: DriveEntry) {
    if (category === 'project') return `/project/${item.id}`;
    if (category === 'document') return item.language === 'drawing' ? `/drawing/${item.id}` : `/doc/${item.id}`;
    return category === 'file' ? filePage(item) : null;
}

function openActions(entry: DriveEntry, options: ItemMenuOptions): MenuAction[] {
    const { category, item } = entry;
    const url = pageUrl(entry);
    if (url) {
        return [
            { label: 'Open', icon: 'mdi:folder-open-outline', color: 'text-green-500', run: () => options.openPage(url) },
            { label: 'Open in new tab', icon: 'mdi:open-in-new', color: 'text-green-500', run: () => window.open(url, '_blank', 'noopener') }
        ];
    }
    if (category === 'folder') return [{ label: 'Open', icon: 'mdi:folder-open-outline', color: 'text-green-500', run: () => options.openFolder(item) }];
    if (fileType(item) === 'font') return [];
    return [{ label: 'Preview', icon: 'mdi:eye-outline', color: 'text-green-500', run: () => options.openPreview(item) }];
}

function detailActions({ category, item }: DriveEntry, options: ItemMenuOptions): MenuAction[] {
    const actions: MenuAction[] = [
        { label: 'View info', icon: 'mdi:information-outline', color: 'text-blue-500', run: () => options.showInfo(item, category) },
        { label: 'Tags', icon: 'mdi:tag-multiple-outline', color: 'text-pink-500', run: () => tagPickerStore.set({ kind: category, id: item.id, name: itemName(item) }) }
    ];
    if (category === 'document' || category === 'project') {
        actions.push({
            label: options.starred ? 'Remove from starred' : 'Add to starred',
            icon: options.starred ? 'mdi:star' : 'mdi:star-outline',
            color: 'text-amber-500',
            run: () => setStarred(category, item.id, !options.starred)
        });
    }
    if (category !== 'file' && options.canShare) {
        actions.push({ label: 'Share', icon: 'mdi:share-variant-outline', color: 'text-[var(--color-accent)]', run: () => options.share(item, category) });
    }
    return actions;
}

function downloadActions({ category, item }: DriveEntry): MenuAction[] {
    const download = (label: string, run: () => void): MenuAction => ({ label, icon: 'mdi:download', color: 'text-teal-500', run });
    if (category === 'folder') return [download('Download ZIP', () => downloadFolder(item.id))];
    if (category === 'project') return [download('Download ZIP', () => downloadProject(item.id))];
    if (category === 'file') return [download('Download', () => downloadFile(fileDataUrl(item), item.name))];
    return [];
}

function exportActions({ category, item }: DriveEntry): MenuAction[] {
    if ((category !== 'document' && category !== 'project') || item.language === 'drawing') return [];
    const name = itemName(item);
    const isLatex = category === 'document' && item.language === 'latex';
    return exportFormatsFor(isLatex).map(({ format, label, icon, color }) => ({
        label,
        icon,
        color,
        run: () => {
            exportSavedItem(category, item.id, format, name).catch((error) => alert(`Could not export ${name} as ${formatName(format)}.\n\n${error.message}`));
        }
    }));
}

function changeActions({ category, item }: DriveEntry, options: ItemMenuOptions): MenuAction[] {
    if (options.readOnly) return [];
    const actions: MenuAction[] = [
        { label: 'Rename', icon: 'mdi:pencil-outline', color: 'text-yellow-500', run: () => options.rename(item.id, itemName(item), category) }
    ];
    if (category === 'document' || category === 'project') {
        actions.push({ label: 'Duplicate', icon: 'mdi:content-copy', color: 'text-indigo-500', run: () => options.duplicate(item.id, category) });
    }
    if (category === 'folder') {
        actions.push({ label: 'Turn into a project', icon: 'mdi:folder-star', color: 'text-indigo-500', run: () => options.turnIntoProject(item.id, itemName(item)) });
    }
    actions.push({ label: 'Delete', icon: 'mdi:trash-can-outline', danger: true, run: () => options.remove(item.id, category, itemName(item)) });
    return actions;
}

function filledGroups(groups: MenuGroup[]) {
    return groups.filter((group) => group.actions.length > 0);
}

export function itemMenuGroups(entry: DriveEntry, options: ItemMenuOptions): MenuGroup[] {
    return filledGroups([
        { actions: openActions(entry, options) },
        { actions: [...detailActions(entry, options), ...downloadActions(entry)] },
        { title: 'Export', icon: 'mdi:export-variant', actions: exportActions(entry) },
        { actions: changeActions(entry, options) }
    ]);
}

const MENU_ITEMS = ['Document', 'Project', 'Drawing', 'Folder'];

function asMenuAction({ label, icon, color, action }: NewItem): MenuAction {
    return { label, icon, color, run: action };
}

export function workspaceMenuGroups({ canCreate, createItems, upload, viewActions }: {
    canCreate: boolean;
    createItems: NewItem[];
    upload: () => void;
    viewActions: MenuAction[];
}): MenuGroup[] {
    const creating: MenuGroup[] = [
        { actions: [{ label: 'Upload files', icon: 'mdi:tray-arrow-up', color: 'text-[var(--color-accent)]', run: upload }] },
        { title: 'New', icon: 'mdi:plus', actions: createItems.filter((item) => MENU_ITEMS.includes(item.label)).map(asMenuAction) }
    ];
    return filledGroups([...(canCreate ? creating : []), { actions: viewActions }]);
}
