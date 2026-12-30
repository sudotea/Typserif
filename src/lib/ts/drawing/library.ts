const SAVE_DELAY_MS = 1000;
const BROWSER_LIBRARY_KEY = 'drawing-library';
const NOT_SIGNED_IN = 401;

export interface DrawingLibrary {
    account_id: string | null;
    team_name: string | null;
    items: unknown[];
    can_edit: boolean;
}

function browserLibrary(): DrawingLibrary {
    let items: unknown = null;
    try {
        items = JSON.parse(localStorage.getItem(BROWSER_LIBRARY_KEY) ?? '[]');
    } catch {}
    return { account_id: null, team_name: null, items: Array.isArray(items) ? items : [], can_edit: true };
}

async function saveLibrary(accountId: string | null, items: readonly unknown[]) {
    if (accountId === null) {
        localStorage.setItem(BROWSER_LIBRARY_KEY, JSON.stringify(items));
        return;
    }
    await fetch('/api/drawings/library', {
        method: 'PUT',
        headers: { 'Content-Type': 'application/json' },
        body: JSON.stringify({ account_id: accountId, items })
    });
}

export async function loadDrawingLibrary(documentId: string): Promise<DrawingLibrary | null> {
    try {
        const res = await fetch(`/api/drawings/library?document_id=${encodeURIComponent(documentId)}`);
        if (res.status === NOT_SIGNED_IN) return browserLibrary();
        return res.ok ? await res.json() : null;
    } catch {
        return null;
    }
}

export function librarySaver(library: DrawingLibrary) {
    let timer: ReturnType<typeof setTimeout> | undefined;
    let lastSaved = JSON.stringify(library.items);
    return (items: readonly unknown[]) => {
        if (!library.can_edit) return;
        const serialized = JSON.stringify(items);
        if (serialized === lastSaved) return;
        clearTimeout(timer);
        timer = setTimeout(() => {
            lastSaved = serialized;
            saveLibrary(library.account_id, items).catch(() => {});
        }, SAVE_DELAY_MS);
    };
}
