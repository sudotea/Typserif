import { tidyRuns, type Block, type ListItem, type TextRun, type TextStyle } from './blocks';
import { readTable } from './read-table';

const SKIPPED_TAGS = new Set(['script', 'style', 'head', 'title', 'meta', 'link', 'template', 'svg', 'button', 'input', 'select', 'textarea', 'colgroup']);
const BLOCK_TAGS = new Set([
	'address', 'article', 'aside', 'body', 'center', 'dd', 'details', 'div', 'dl', 'dt', 'figcaption', 'figure', 'footer', 'form',
	'header', 'main', 'nav', 'p', 'section', 'summary'
]);
const CODE_TAGS = new Set(['code', 'kbd', 'samp', 'tt']);
const SAFE_LINK = /^(https?:|mailto:)/i;
const WORD_LIST = /mso-list:\s*l\d+\s+level(\d+)/i;
const WORD_LIST_MARKER = /mso-list:\s*ignore/i;
const ORDERED_MARKER = /^\s*\(?[0-9a-z]+[.)]/i;
const BOLD_WEIGHT = 600;

interface OpenItem {
	level: number;
	ordered: boolean;
	block: ListItem | null;
}

interface Context {
	style: TextStyle;
	heading: number;
	quote: boolean;
	list: { level: number; ordered: boolean } | null;
	item: OpenItem | null;
}

const rootContext: Context = { style: {}, heading: 0, quote: false, list: null, item: null };

const styleText = (element: Element) => element.getAttribute('style') ?? '';

function tagStyle(tag: string, element: Element): TextStyle {
	if (tag === 'b' || tag === 'strong') return { bold: true };
	if (tag === 'i' || tag === 'em') return { italic: true };
	if (tag === 'u' || tag === 'ins') return { underline: true };
	if (tag === 's' || tag === 'del' || tag === 'strike') return { strike: true };
	if (tag === 'sub') return { script: 'sub' };
	if (tag === 'sup') return { script: 'super' };
	if (CODE_TAGS.has(tag)) return { code: true };
	const address = tag === 'a' ? (element.getAttribute('href') ?? '') : '';
	return SAFE_LINK.test(address) ? { link: address } : {};
}

function cssStyle(element: Element): TextStyle {
	const css = (element as HTMLElement).style;
	if (!css) return {};
	const style: TextStyle = {};
	const weight = css.fontWeight;
	if (weight) style.bold = weight === 'bold' || weight === 'bolder' || Number(weight) >= BOLD_WEIGHT;
	if (css.fontStyle) style.italic = css.fontStyle === 'italic' || css.fontStyle === 'oblique';
	const decoration = `${css.textDecorationLine} ${css.textDecoration}`;
	if (decoration.includes('underline')) style.underline = true;
	if (decoration.includes('line-through')) style.strike = true;
	if (css.verticalAlign === 'sub') style.script = 'sub';
	if (css.verticalAlign === 'super') style.script = 'super';
	return style;
}

class HtmlReader {
	blocks: Block[] = [];
	private runs: TextRun[] = [];

	read(node: Node, context: Context) {
		for (const child of node.childNodes) {
			if (child.nodeType === Node.TEXT_NODE) this.addText(child.textContent ?? '', context);
			else if (child.nodeType === Node.ELEMENT_NODE) this.readElement(child as Element, context);
		}
	}

	private addText(text: string, context: Context) {
		const style = { ...context.style };
		if (context.heading > 0) delete style.bold;
		if (style.link) delete style.underline;
		this.runs.push({ ...style, text: text.replace(/[\s\u00a0]+/g, ' ') });
	}

	finish(context: Context) {
		const runs = tidyRuns(this.runs);
		this.runs = [];
		if (runs.length === 0) return;
		if (context.heading > 0) this.blocks.push({ kind: 'heading', level: context.heading, runs });
		else if (context.item) this.addToItem(context.item, runs);
		else this.blocks.push({ kind: context.quote ? 'quote' : 'paragraph', runs });
	}

	private addToItem(item: OpenItem, runs: TextRun[]) {
		if (item.block) {
			item.block.runs.push({ text: '\n' }, ...runs);
			return;
		}
		item.block = { kind: 'item', level: item.level, ordered: item.ordered, runs };
		this.blocks.push(item.block);
	}

	private readBlock(element: Element, outer: Context, inner: Context) {
		this.finish(outer);
		this.read(element, inner);
		this.finish(inner);
	}

	private readElement(element: Element, outer: Context) {
		const tag = element.localName;
		if (SKIPPED_TAGS.has(tag) || WORD_LIST_MARKER.test(styleText(element))) return;
		const context: Context = { ...outer, style: { ...outer.style, ...tagStyle(tag, element), ...cssStyle(element) } };

		if (tag === 'br') this.runs.push({ text: '\n' });
		else if (tag === 'hr') this.addBlock({ kind: 'rule' }, outer);
		else if (tag === 'pre') this.addBlock({ kind: 'code', text: (element.textContent ?? '').replace(/\n$/, '') }, outer);
		else if (tag === 'table') this.addTable(element as HTMLTableElement, outer);
		else if (/^h[1-6]$/.test(tag)) this.readBlock(element, outer, { ...context, heading: Number(tag[1]), item: null });
		else if (tag === 'blockquote') this.readBlock(element, outer, { ...context, quote: true });
		else if (tag === 'ul' || tag === 'ol') this.readList(element, outer, context);
		else if (tag === 'li') this.readListItem(element, outer, context);
		else if (WORD_LIST.test(styleText(element))) this.readWordListItem(element, outer, context);
		else if (BLOCK_TAGS.has(tag)) this.readBlock(element, outer, context);
		else this.read(element, context);
	}

	private addBlock(block: Block, outer: Context) {
		this.finish(outer);
		this.blocks.push(block);
	}

	private addTable(element: HTMLTableElement, outer: Context) {
		const table = readTable(element, readCell);
		if (table) this.addBlock(table, outer);
		else this.readBlock(element, outer, outer);
	}

	private readList(element: Element, outer: Context, context: Context) {
		const level = outer.list ? outer.list.level + 1 : 0;
		this.readBlock(element, outer, { ...context, list: { level, ordered: element.localName === 'ol' }, item: null });
	}

	private readListItem(element: Element, outer: Context, context: Context) {
		const list = outer.list ?? { level: 0, ordered: false };
		this.readBlock(element, outer, { ...context, list, item: { ...list, block: null } });
	}

	private readWordListItem(element: Element, outer: Context, context: Context) {
		const level = Number(WORD_LIST.exec(styleText(element))?.[1] ?? 1) - 1;
		const marker = [...element.querySelectorAll('span')].find((span) => WORD_LIST_MARKER.test(styleText(span)));
		const ordered = ORDERED_MARKER.test(marker?.textContent ?? '');
		this.readBlock(element, outer, { ...context, item: { level, ordered, block: null } });
	}
}

function readBlocks(root: Node): Block[] {
	const reader = new HtmlReader();
	reader.read(root, rootContext);
	reader.finish(rootContext);
	return reader.blocks;
}

function readCell(cell: Element): TextRun[] {
	const runs = readBlocks(cell).flatMap((block): TextRun[] => {
		if (block.kind === 'code') return [{ text: block.text, code: true }, { text: ' ' }];
		if (block.kind === 'rule') return [];
		if (block.kind === 'table') return [...block.rows.flat().flatMap((nested) => [...nested, { text: ' ' }])];
		return [...block.runs, { text: ' ' }];
	});
	return tidyRuns(runs.map((run) => ({ ...run, text: run.text.replaceAll('\n', ' ') })));
}

export function readHtml(html: string): Block[] {
	return readBlocks(new DOMParser().parseFromString(html, 'text/html').body);
}
