import { derived, readable, writable } from 'svelte/store';
import type { Diagnostic, SpeakerNote } from './preview/typst-api';

export const themeStore = writable('Cerberus');
export type ModePreference = 'light' | 'dark' | 'system';
export const modePreferenceStore = writable<ModePreference>('system');

const systemDarkStore = readable(true, (set) => {
    if (typeof window === 'undefined') return;
    const query = window.matchMedia('(prefers-color-scheme: dark)');
    const update = () => set(query.matches);
    update();
    query.addEventListener('change', update);
    return () => query.removeEventListener('change', update);
});

export const darkModeStore = derived([modePreferenceStore, systemDarkStore], ([preference, systemDark]) =>
    preference === 'system' ? systemDark : preference === 'dark'
);

export type TextSize = 'small' | 'default' | 'large';
export const textSizeStore = writable<TextSize>('default');
export const highContrastStore = writable(false);
export const driveSidebarCollapsedStore = writable(false);
export const settingsSidebarCollapsedStore = writable(false);
export const fileTreeCollapsedStore = writable(false);
export const outlineVisibleStore = writable(false);
export const outlineWidthStore = writable(224);
export const driveViewModeStore = writable<'grid' | 'list'>('grid');
export const showRecentItemsStore = writable(true);
export const editorViewStore = writable<any>(null);
export const documentZoomStore = writable(100);
export const commentsSidebarOpen = writable(false);
export const editorErrors = writable<Diagnostic[]>([]);
export const documentStatsStore = writable<{pages: number; words: number; characters: number; characters_excluding_spaces: number} | null>(null);
export const speakerNotesStore = writable<(SpeakerNote | null)[]>([]);

export interface AwarenessUser {
    clientId: number;
    id?: string | null;
    name: string;
    avatar?: string | null;
    color: string;
    colorLight: string;
    session?: string;
    activeFile?: string | null;
    isLocal?: boolean;
    isApp?: boolean;
    mode?: EditingMode | null;
}

export type EditingMode = 'editing' | 'suggesting' | 'viewing';

export const projectFileNamesStore = writable<Record<string, string>>({});
export const connectedUsers = writable<AwarenessUser[]>([]);


if (typeof window !== 'undefined') {
    const savedTheme = localStorage.getItem('editor-theme');
    const savedDark = localStorage.getItem('editor-dark-mode');
    const savedZoom = localStorage.getItem('editor-document-zoom');
    const savedTextSize = localStorage.getItem('text-size');
    const savedHighContrast = localStorage.getItem('high-contrast');
    const savedDriveSidebarCollapsed = localStorage.getItem('drive-sidebar-collapsed');
    const savedSettingsSidebarCollapsed = localStorage.getItem('settings-sidebar-collapsed');
    const savedFileTreeCollapsed = localStorage.getItem('file-tree-collapsed');
    const savedOutlineVisible = localStorage.getItem('outline-visible');
    const savedOutlineWidth = Number(localStorage.getItem('outline-width'));
    const savedDriveViewMode = localStorage.getItem('drive-view-mode');
    const savedShowRecentItems = localStorage.getItem('show-recent-items');

    if (savedTheme) themeStore.set(savedTheme);
    if (savedDark === 'true' || savedDark === 'false') modePreferenceStore.set(savedDark === 'true' ? 'dark' : 'light');
    if (savedZoom !== null) documentZoomStore.set(parseInt(savedZoom, 10));
    if (savedTextSize === 'small' || savedTextSize === 'large') textSizeStore.set(savedTextSize);
    if (savedHighContrast !== null) highContrastStore.set(savedHighContrast === 'true');
    if (savedDriveSidebarCollapsed !== null) driveSidebarCollapsedStore.set(savedDriveSidebarCollapsed === 'true');
    if (savedSettingsSidebarCollapsed !== null) settingsSidebarCollapsedStore.set(savedSettingsSidebarCollapsed === 'true');
    if (savedFileTreeCollapsed !== null) fileTreeCollapsedStore.set(savedFileTreeCollapsed === 'true');
    if (savedOutlineVisible !== null) outlineVisibleStore.set(savedOutlineVisible === 'true');
    if (savedOutlineWidth > 0) outlineWidthStore.set(savedOutlineWidth);
    if (savedDriveViewMode === 'grid' || savedDriveViewMode === 'list') driveViewModeStore.set(savedDriveViewMode);
    if (savedShowRecentItems !== null) showRecentItemsStore.set(savedShowRecentItems === 'true');

    themeStore.subscribe(value => {
        localStorage.setItem('editor-theme', value);
        document.documentElement.dataset.colorTheme = value;
    });
    modePreferenceStore.subscribe(value => localStorage.setItem('editor-dark-mode', value === 'system' ? 'system' : String(value === 'dark')));
    darkModeStore.subscribe(value => {
        document.documentElement.dataset.theme = value ? 'dark' : 'light';
        document.documentElement.classList.toggle('dark', value);
    });
    documentZoomStore.subscribe(value => localStorage.setItem('editor-document-zoom', value.toString()));
    driveSidebarCollapsedStore.subscribe(value => localStorage.setItem('drive-sidebar-collapsed', value.toString()));
    settingsSidebarCollapsedStore.subscribe(value => localStorage.setItem('settings-sidebar-collapsed', value.toString()));
    fileTreeCollapsedStore.subscribe(value => localStorage.setItem('file-tree-collapsed', value.toString()));
    outlineVisibleStore.subscribe(value => localStorage.setItem('outline-visible', value.toString()));
    outlineWidthStore.subscribe(value => localStorage.setItem('outline-width', value.toString()));
    driveViewModeStore.subscribe(value => localStorage.setItem('drive-view-mode', value));
    showRecentItemsStore.subscribe(value => localStorage.setItem('show-recent-items', value.toString()));
    textSizeStore.subscribe(value => {
        localStorage.setItem('text-size', value);
        document.documentElement.dataset.textSize = value;
    });
    highContrastStore.subscribe(value => {
        localStorage.setItem('high-contrast', value.toString());
        if (value) {
            document.documentElement.dataset.contrast = 'high';
        } else {
            delete document.documentElement.dataset.contrast;
        }
    });
}
