import { latexSectionCommands } from '../latex-actions';
import type { Block, ListItem, PasteSyntax } from './blocks';
import { writeTable } from './write-table';
import { codeFence, writeText } from './write-text';

function withEvenLevels(items: ListItem[]): ListItem[] {
	const openLevels: number[] = [];
	return items.map((item) => {
		while (openLevels.length > 0 && openLevels[openLevels.length - 1] >= item.level) openLevels.pop();
		openLevels.push(item.level);
		return { ...item, level: openLevels.length - 1 };
	});
}

function writeMarkedList(items: ListItem[], syntax: 'typst' | 'markdown') {
	const indentSize = syntax === 'typst' ? 2 : 3;
	const orderedMarker = syntax === 'typst' ? '+' : '1.';
	return items
		.map((item) => {
			const indent = ' '.repeat(indentSize * item.level);
			const marker = item.ordered ? orderedMarker : '-';
			const text = writeText(item.runs, syntax).replaceAll('\n', `\n${indent}${' '.repeat(marker.length + 1)}`);
			return `${indent}${marker} ${text}`;
		})
		.join('\n');
}

function writeLatexList(items: ListItem[]) {
	const lines: string[] = [];
	const open: string[] = [];
	const indent = () => '  '.repeat(open.length);
	const closeLast = () => {
		const environment = open.pop();
		lines.push(`${indent()}\\end{${environment}}`);
	};
	for (const item of items) {
		const environment = item.ordered ? 'enumerate' : 'itemize';
		while (open.length > item.level + 1) closeLast();
		if (open.length === item.level + 1 && open.at(-1) !== environment) closeLast();
		if (open.length < item.level + 1) {
			lines.push(`${indent()}\\begin{${environment}}`);
			open.push(environment);
		}
		lines.push(`${indent()}\\item ${writeText(item.runs, 'latex')}`);
	}
	while (open.length > 0) closeLast();
	return lines.join('\n');
}

function writeList(items: ListItem[], syntax: PasteSyntax) {
	const levelled = withEvenLevels(items);
	return syntax === 'latex' ? writeLatexList(levelled) : writeMarkedList(levelled, syntax);
}

function writeHeading(level: number, title: string, syntax: PasteSyntax) {
	const text = title.replaceAll('\n', ' ');
	if (syntax === 'typst') return `${'='.repeat(level)} ${text}`;
	if (syntax === 'markdown') return `${'#'.repeat(level)} ${text}`;
	return `\\${latexSectionCommands[Math.min(level, latexSectionCommands.length) - 1]}{${text}}`;
}

function writeQuote(text: string, syntax: PasteSyntax) {
	if (syntax === 'typst') return `#quote(block: true)[\n  ${text.replaceAll('\n', '\n  ')}\n]`;
	if (syntax === 'markdown') return `> ${text.replaceAll('\n', '\n> ')}`;
	return `\\begin{quote}\n${text}\n\\end{quote}`;
}

function writeCode(text: string, syntax: PasteSyntax) {
	if (syntax === 'latex') return `\\begin{verbatim}\n${text}\n\\end{verbatim}`;
	const fence = codeFence(text);
	return `${fence}\n${text}\n${fence}`;
}

const rules: Record<PasteSyntax, string> = { typst: '#line(length: 100%)', latex: '\\hrulefill', markdown: '---' };

function writeBlock(block: Exclude<Block, ListItem>, syntax: PasteSyntax): string {
	switch (block.kind) {
		case 'heading':
			return writeHeading(block.level, writeText(block.runs.map((run) => ({ ...run, text: run.text.replaceAll('\n', ' ') })), syntax), syntax);
		case 'paragraph':
			return writeText(block.runs, syntax);
		case 'quote':
			return writeQuote(writeText(block.runs, syntax), syntax);
		case 'code':
			return writeCode(block.text, syntax);
		case 'rule':
			return rules[syntax];
		case 'table':
			return writeTable(block, syntax);
	}
}

export function writeBlocks(blocks: Block[], syntax: PasteSyntax): string {
	const parts: string[] = [];
	let items: ListItem[] = [];
	const finishList = () => {
		if (items.length > 0) parts.push(writeList(items, syntax));
		items = [];
	};
	for (const block of blocks) {
		if (block.kind === 'item') {
			items.push(block);
			continue;
		}
		finishList();
		parts.push(writeBlock(block, syntax));
	}
	finishList();
	return parts.join('\n\n');
}
