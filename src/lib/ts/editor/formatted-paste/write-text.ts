import { escapeLatexText, escapeTypstText } from '../captions';
import type { PasteSyntax, TextRun } from './blocks';

const WORD_CHARACTER = /[\p{L}\p{N}]/u;
const TYPST_NUMBER_MARKER = /^(\d+)\.(?=\s)/;
const TYPST_CALL_CONTINUES = /^[([.;]/;
const MARKDOWN_SPECIAL_CHARACTERS = /[\\`*_[\]<]/g;
const MARKDOWN_LINE_MARKER = /^(#{1,6}\s|[-+>]|\d+(?=\.\s))/;

interface Neighbours {
	before: string;
	after: string;
}

function mapLines(text: string, lineBreak: string, escape: (line: string) => string) {
	return text.split('\n').map(escape).join(lineBreak);
}

export function typstString(text: string) {
	return `"${text.replace(/\\/g, `\\\\`).replace(/"/g, `\\"`).replace(/\n/g, `\\n`)}"`;
}

function longestBacktickRun(text: string) {
	return Math.max(0, ...[...text.matchAll(/`+/g)].map((match) => match[0].length));
}

export function codeFence(text: string) {
	return '`'.repeat(Math.max(3, longestBacktickRun(text) + 1));
}

function typstMarkup(content: string, marker: string, name: string, { before, after }: Neighbours) {
	const isInsideWord = WORD_CHARACTER.test(before) || WORD_CHARACTER.test(after);
	return isInsideWord ? `#${name}[${content}]` : `${marker}${content}${marker}`;
}

function typstLine(line: string) {
	return escapeTypstText(line).replace(TYPST_NUMBER_MARKER, '$1\\.');
}

function typstText(run: TextRun, neighbours: Neighbours) {
	let content = mapLines(run.text, ' \\\n', typstLine);
	if (run.code) content = run.text.includes('`') ? `#raw(${typstString(run.text)})` : `\`${run.text}\``;
	if (run.script) content = `#${run.script}[${content}]`;
	if (run.strike) content = `#strike[${content}]`;
	if (run.underline) content = `#underline[${content}]`;
	const outside = run.link ? { before: '', after: '' } : neighbours;
	if (run.italic) content = typstMarkup(content, '_', 'emph', run.bold ? { before: '', after: '' } : outside);
	if (run.bold) content = typstMarkup(content, '*', 'strong', outside);
	return run.link ? `#link(${typstString(run.link)})[${content}]` : content;
}

function writeTypst(runs: TextRun[]) {
	let written = '';
	for (let index = runs.length - 1; index >= 0; index--) {
		const neighbours = { before: runs[index - 1]?.text.at(-1) ?? '', after: runs[index + 1]?.text[0] ?? '' };
		const text = typstText(runs[index], neighbours);
		const endsWithCall = text.startsWith('#') && /[\])]$/.test(text);
		written = `${text}${endsWithCall && TYPST_CALL_CONTINUES.test(written) ? ';' : ''}${written}`;
	}
	return written;
}

export function latexAddress(address: string) {
	return address.replace(/[\\{}]/g, encodeURIComponent).replace(/[%#]/g, '\\$&');
}

function writeLatex(run: TextRun) {
	let content = mapLines(run.text, ' \\\\\n', escapeLatexText);
	if (run.code) content = `\\texttt{${content}}`;
	if (run.script) content = `\\text${run.script === 'sub' ? 'subscript' : 'superscript'}{${content}}`;
	if (run.underline) content = `\\underline{${content}}`;
	if (run.italic) content = `\\textit{${content}}`;
	if (run.bold) content = `\\textbf{${content}}`;
	return run.link ? `\\href{${latexAddress(run.link)}}{${content}}` : content;
}

export function markdownAddress(address: string) {
	return address.replace(/[\s()<>]/g, (character) => `%${character.charCodeAt(0).toString(16).padStart(2, '0')}`);
}

function markdownCode(text: string) {
	const fence = '`'.repeat(longestBacktickRun(text) + 1);
	const padding = text.includes('`') ? ' ' : '';
	return `${fence}${padding}${text}${padding}${fence}`;
}

function markdownLine(line: string) {
	return line.replace(MARKDOWN_SPECIAL_CHARACTERS, '\\$&').replace(MARKDOWN_LINE_MARKER, (marker) => (/^\d/.test(marker) ? `${marker}\\` : `\\${marker}`));
}

function writeMarkdown(run: TextRun) {
	let content = run.code ? markdownCode(run.text) : mapLines(run.text, '\\\n', markdownLine);
	if (run.script) content = run.script === 'sub' ? `<sub>${content}</sub>` : `<sup>${content}</sup>`;
	if (run.strike) content = `~~${content}~~`;
	if (run.italic) content = `*${content}*`;
	if (run.bold) content = `**${content}**`;
	return run.link ? `[${content}](${markdownAddress(run.link)})` : content;
}

export function writeText(runs: TextRun[], syntax: PasteSyntax): string {
	if (syntax === 'typst') return writeTypst(runs);
	return runs.map(syntax === 'latex' ? writeLatex : writeMarkdown).join('');
}
