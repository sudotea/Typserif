import { derived, get, writable } from 'svelte/store';
import { userStore } from '../account/auth';

const NAME_KEY = 'guest-name';
const ID_KEY = 'guest-id';
const GUEST_ID_PREFIX = 'guest:';
export const MAX_GUEST_NAME_LENGTH = 40;

function savedValue(key: string) {
    return typeof localStorage === 'undefined' ? '' : (localStorage.getItem(key) ?? '');
}

function saveValue(key: string, value: string) {
    if (typeof localStorage !== 'undefined') localStorage.setItem(key, value);
}

export const guestNameStore = writable(savedValue(NAME_KEY));
const guestIdStore = writable(savedValue(ID_KEY));

guestNameStore.subscribe((name) => saveValue(NAME_KEY, name));

export const reviewerIdStore = derived([userStore, guestIdStore], ([user, guestId]) => user?.id ?? (guestId || null));

export function guestName(): string | null {
    return get(userStore) ? null : get(guestNameStore).trim() || null;
}

export function rememberGuest(authorId: string) {
    if (!authorId.startsWith(GUEST_ID_PREFIX)) return;
    guestIdStore.set(authorId);
    saveValue(ID_KEY, authorId);
}
