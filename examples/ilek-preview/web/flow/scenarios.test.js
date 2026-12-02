import { expect, test } from 'bun:test';
import { parseRange } from './ranges.ts';
import * as counter from './scenarios/counter.ts';
import * as hello from './scenarios/hello.ts';
import * as todos from './scenarios/todos.ts';

for (const [name, { scenarios, startLine }] of Object.entries({ hello, counter, todos })) {
  const source = await Bun.file(new URL(`../../src/${name}.rs`, import.meta.url)).text();
  const lines = source.split('\n');

  test(`${name}: initial source position`, () => {
    expect(startLine).toBeGreaterThanOrEqual(1);
    expect(startLine).toBeLessThanOrEqual(lines.length);
  });

  for (const [path, responses] of Object.entries(scenarios)) {
    for (const [status, steps] of Object.entries(responses)) {
      test(`${path} ${status}: source ranges`, () => {
        for (const step of steps) {
          const ranges = typeof step.range === 'string' ? [step.range] : step.range;
          for (const range of ranges) {
            expect(() => parseRange(range, lines), range).not.toThrow();
          }
        }
      });
    }
  }
}
