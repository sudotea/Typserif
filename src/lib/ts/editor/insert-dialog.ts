import { writable } from 'svelte/store';

export type InsertDialog = 'image' | 'table' | 'table-editor' | 'data-table' | 'new-drawing' | 'document' | 'symbol' | 'emoji' | 'figure-grid' | 'notation';

export const insertDialogStore = writable<InsertDialog | null>(null);

const uploadDialogs: InsertDialog[] = ['image', 'figure-grid', 'data-table'];

const accountDialogs: InsertDialog[] = ['new-drawing', 'document'];

export function canUseDialog(dialog: InsertDialog, isSignedIn: boolean, canUpload: boolean) {
    if (!isSignedIn && accountDialogs.includes(dialog)) return false;
    return canUpload || !uploadDialogs.includes(dialog);
}

export function availableInsertOptions(isSignedIn: boolean) {
    return insertOptions.filter((option) => canUseDialog(option.dialog, isSignedIn, isSignedIn));
}

const insertOptions: { dialog: InsertDialog; label: string; icon: string }[] = [
    { dialog: 'image', label: 'Image', icon: 'mdi:image-outline' },
    { dialog: 'figure-grid', label: 'Figure grid', icon: 'mdi:view-grid-outline' },
    { dialog: 'notation', label: 'Notation table', icon: 'mdi:sigma' },
    { dialog: 'table', label: 'Table', icon: 'mdi:table' },
    { dialog: 'table-editor', label: 'Edit table', icon: 'mdi:table-edit' },
    { dialog: 'data-table', label: 'Table from file', icon: 'mdi:table-arrow-down' },
    { dialog: 'new-drawing', label: 'New drawing', icon: 'mdi:draw' },
    { dialog: 'document', label: 'Document', icon: 'mdi:file-document-outline' },
    { dialog: 'symbol', label: 'Symbol', icon: 'mdi:omega' },
    { dialog: 'emoji', label: 'Emoji', icon: 'mdi:emoticon-happy-outline' }
];
