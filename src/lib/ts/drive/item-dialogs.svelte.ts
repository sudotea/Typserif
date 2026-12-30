import { get } from 'svelte/store';
import { itemEndpoint } from './bulk';
import type { DriveCategory } from './filters';
import { turnFolderIntoProject } from './folder-projects';
import type { DriveListing } from './listing.svelte';
import { trashRetentionStore } from './trash';
import { announceDeleted, announceRenamed, canUndoDelete } from './undo';

export type ShareKind = 'document' | 'project' | 'folder';

interface NamedItem {
    id: string;
    type: DriveCategory;
    name: string;
}

interface DialogActions {
    listing: DriveListing;
    reload: () => void;
    closeMenu: () => void;
}

export class ItemDialogs {
    sharing = $state<{ id: string; kind: ShareKind; drawing: boolean } | null>(null);
    deleting = $state<NamedItem | null>(null);
    renaming = $state<NamedItem | null>(null);
    converting = $state<{ id: string; name: string } | null>(null);
    info = $state<any>(null);

    constructor(private actions: DialogActions) {}

    share = (item: any, kind: ShareKind = 'document') => {
        this.sharing = { id: item.id, kind, drawing: kind === 'document' && item.language === 'drawing' };
        this.actions.closeMenu();
    };

    showInfo = (item: any, type: string) => {
        this.info = { ...item, type };
        this.actions.closeMenu();
    };

    startRename = (id: string, name: string, type: DriveCategory) => {
        this.renaming = { id, type, name };
        this.actions.closeMenu();
    };

    startDelete = (id: string, type: DriveCategory, name: string) => {
        this.actions.closeMenu();
        if (canUndoDelete(get(trashRetentionStore))) this.remove({ id, type, name });
        else this.deleting = { id, type, name };
    };

    startConvert = (id: string, name: string) => {
        this.converting = { id, name };
        this.actions.closeMenu();
    };

    async convert(folderId: string) {
        this.converting = null;
        try {
            await turnFolderIntoProject(folderId);
        } catch (error) {
            alert((error as Error).message);
        }
        this.actions.reload();
    }

    async remove({ id, type, name }: NamedItem) {
        this.deleting = null;
        const response = await fetch(itemEndpoint(type, id), { method: 'DELETE' });
        if (!response.ok) return;
        const { listing, reload } = this.actions;
        listing.remove(type, id);
        if (canUndoDelete(get(trashRetentionStore))) announceDeleted([{ category: type, id }], `'${name}'`, reload);
    }

    async rename(typedName: string) {
        const item = this.renaming;
        const name = typedName.trim();
        if (!item || !name) return;
        const response = await fetch(itemEndpoint(item.type, item.id), {
            method: 'PATCH',
            headers: { 'Content-Type': 'application/json' },
            body: JSON.stringify({ title: name, name })
        });
        if (!response.ok) {
            alert((await response.text()) || 'This item could not be renamed.');
            return;
        }
        this.renaming = null;
        this.actions.reload();
        if (item.name && item.name !== name) announceRenamed({ category: item.type, id: item.id }, item.name, name, this.actions.reload);
    }
}
