import { type ParseOptions, parse, render } from 'sugar-high/core';
import * as css from 'sugar-high/lang/css';
import * as rust from 'sugar-high/lang/rust';
import * as toml from 'sugar-high/lang/toml';
import * as typescript from 'sugar-high/lang/typescript';

const grammars = new Map<string, ParseOptions>([
  ['css', css],
  ['rust', rust],
  ['toml', toml],
  ['ts', typescript],
  ['typescript', typescript],
]);

const codeBlocks = document.querySelectorAll<HTMLElement>(
  'article > pre > code[data-lang], article > .stage-code > pre > code[data-lang]',
);

for (const code of codeBlocks) {
  const grammar = grammars.get(code.dataset.lang ?? '');
  if (!grammar) continue;

  const source = code.textContent.replace(/\r\n/g, '\n').replace(/\n$/, '');
  const parsed = parse(source, grammar);
  code.innerHTML = render(parsed);
  code.style.setProperty('--code-line-digits', String(String(parsed.lines.length).length));
}
