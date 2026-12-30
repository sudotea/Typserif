import { hasFormatting, type Block, type PasteSyntax } from './blocks';
import { readHtml } from './read-html';
import { latexAddress, markdownAddress, typstString } from './write-text';

const CODE_EDITOR_TYPE = 'vscode-editor-data';
const MAX_HTML_LENGTH = 4_000_000;
const SINGLE_ADDRESS = /^(https?:\/\/|mailto:)\S+$/i;

export function formattedBlocks(data: DataTransfer | null): Block[] | null {
	if (!data || data.types.includes(CODE_EDITOR_TYPE)) return null;
	const html = data.getData('text/html');
	if (!html || html.length > MAX_HTML_LENGTH) return null;
	const blocks = readHtml(html);
	return hasFormatting(blocks) ? blocks : null;
}

export function linkOver(selected: string, pasted: string, syntax: PasteSyntax): string | null {
	const address = pasted.trim();
	const text = selected.trim();
	if (!text || text.includes('\n') || SINGLE_ADDRESS.test(text) || !SINGLE_ADDRESS.test(address)) return null;
	const link = {
		typst: `#link(${typstString(address)})[${text}]`,
		latex: `\\href{${latexAddress(address)}}{${text}}`,
		markdown: `[${text}](${markdownAddress(address)})`
	}[syntax];
	return selected.replace(text, () => link);
}
