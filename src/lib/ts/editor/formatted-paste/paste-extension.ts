import { syntaxTree } from '@codemirror/language';
import type { EditorState, Extension } from '@codemirror/state';
import { EditorView } from '@codemirror/view';
import { get } from 'svelte/store';
import type { EditorFileKind } from '../file-kind';
import { editorSettingsStore } from '../settings';
import type { Block, PasteSyntax } from './blocks';
import { formattedBlocks, linkOver } from './clipboard';
import { writeBlocks } from './write-blocks';

const MARKUP_NODES = new Set(['Markup', 'ContentBlock']);
const CODE_NODES = new Set([
	'Raw', 'Equation', 'Str', 'LineComment', 'BlockComment', 'CodeBlock', 'Args', 'Code', 'Params', 'Array', 'Dict', 'Parenthesized',
	'FencedCode', 'InlineCode'
]);

function pasteSyntax(kind: EditorFileKind): PasteSyntax | null {
	return kind === 'typst' || kind === 'latex' || kind === 'markdown' ? kind : null;
}

function isInsideCode(state: EditorState, position: number) {
	for (let node = syntaxTree(state).resolveInner(position, -1); ; ) {
		const isClosedBefore = node.to === position && node.name !== 'LineComment';
		if (CODE_NODES.has(node.name) && !isClosedBefore) return true;
		if (MARKUP_NODES.has(node.name) || !node.parent) return false;
		node = node.parent;
	}
}

function insertPasted(view: EditorView, text: string) {
	const { from, to } = view.state.selection.main;
	view.dispatch({
		changes: { from, to, insert: text },
		selection: { anchor: from + text.length },
		userEvent: 'input.paste',
		scrollIntoView: true
	});
}

function withSurroundingBreaks(state: EditorState, code: string) {
	const { from, to } = state.selection.main;
	const textBefore = state.sliceDoc(state.doc.lineAt(from).from, from).trim();
	const textAfter = state.sliceDoc(to, state.doc.lineAt(to).to).trim();
	return `${textBefore ? '\n\n' : ''}${code}${textAfter ? '\n\n' : ''}`;
}

function pastedCode(state: EditorState, blocks: Block[], syntax: PasteSyntax) {
	const code = writeBlocks(blocks, syntax);
	const isInline = blocks.length === 1 && blocks[0].kind === 'paragraph';
	return isInline ? code : withSurroundingBreaks(state, code);
}

export function formattedPaste(kind: EditorFileKind): Extension {
	const syntax = pasteSyntax(kind);
	if (!syntax) return [];
	let wantsPlainText = false;

	return EditorView.domEventHandlers({
		keydown(event) {
			wantsPlainText = event.shiftKey && (event.ctrlKey || event.metaKey) && event.key.toLowerCase() === 'v';
			return false;
		},
		keyup() {
			wantsPlainText = false;
			return false;
		},
		paste(event, view) {
			const { state } = view;
			const { main, ranges } = state.selection;
			if (wantsPlainText || state.readOnly || ranges.length > 1 || !get(editorSettingsStore).formattedPaste) return false;
			if (isInsideCode(state, main.from)) return false;

			const link = linkOver(state.sliceDoc(main.from, main.to), event.clipboardData?.getData('text/plain') ?? '', syntax);
			const blocks = link === null ? formattedBlocks(event.clipboardData) : null;
			const text = link ?? (blocks && pastedCode(state, blocks, syntax));
			if (!text) return false;
			event.preventDefault();
			insertPasted(view, text);
			return true;
		}
	});
}
