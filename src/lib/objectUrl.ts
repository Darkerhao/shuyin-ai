export function releaseObjectUrl(url: string | null | undefined) {
  if (url?.startsWith('blob:')) globalThis.URL?.revokeObjectURL?.(url)
}

export function bytesToBase64(bytes: Uint8Array | number[]): string {
  const view = bytes instanceof Uint8Array ? bytes : new Uint8Array(bytes)
  const chunkSize = 0x8000
  const chunks: string[] = []
  for (let offset = 0; offset < view.length; offset += chunkSize) {
    chunks.push(String.fromCharCode(...view.subarray(offset, offset + chunkSize)))
  }
  return globalThis.btoa(chunks.join(''))
}
