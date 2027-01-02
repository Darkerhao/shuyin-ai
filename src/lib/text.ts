export function countChars(text: string): number {
  let count = 0
  for (let i = 0; i < text.length; ) {
    const code = text.codePointAt(i)!
    i += code > 0xffff ? 2 : 1
    count++
  }
  return count
}
