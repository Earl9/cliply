const MAX_PREVIEW_LINES = 300;
const MAX_PREVIEW_CHARACTERS = 32_768;

// Bound both traversal and DOM size. A single minified line must be bounded too.
export function getCodePreview(code: string) {
  let end = Math.min(code.length, MAX_PREVIEW_CHARACTERS);
  let lineCount = 1;
  for (let index = 0; index < end; index += 1) {
    if (code[index] === "\n" && lineCount++ === MAX_PREVIEW_LINES) {
      end = index;
      break;
    }
  }
  // Do not split a UTF-16 surrogate pair at the character budget.
  if (end < code.length && end > 0 && /[\uD800-\uDBFF]/.test(code[end - 1])) end -= 1;
  return { lines: code.slice(0, end).split("\n"), truncated: end < code.length };
}
