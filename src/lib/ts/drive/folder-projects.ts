interface ConvertedFolder {
    id: string;
    name: string;
    folder_kept: boolean;
}

export async function turnFolderIntoProject(folderId: string): Promise<ConvertedFolder> {
    const response = await fetch(`/api/folders/${encodeURIComponent(folderId)}/project`, { method: 'POST' });
    if (!response.ok) throw new Error((await response.text().catch(() => '')) || 'This folder could not be turned into a project.');
    return response.json();
}
