import { shallowRef } from 'vue'

interface Prompt { message: string; title?: string; confirmLabel?: string; destructive?: boolean }
export const confirmation = shallowRef<(Prompt & { returnFocus: globalThis.HTMLElement | null; resolve: (accepted: boolean) => void }) | null>(null)

export function requestConfirmation(prompt: string | Prompt, returnFocusId?: string): Promise<boolean> {
  // A second action must not inherit the answer to a different confirmation.
  if (confirmation.value) return Promise.resolve(false)
  const content = typeof prompt === 'string' ? { message: prompt } : prompt
  const returnFocus = returnFocusId ? globalThis.document.getElementById(returnFocusId) : null
  return new Promise(resolve => { confirmation.value = { ...content, returnFocus, resolve } })
}

export function settleConfirmation(accepted: boolean) {
  const pending = confirmation.value
  confirmation.value = null
  pending?.resolve(accepted)
}

export function confirmBookDeletion(title: string, returnFocusId: string) {
  return requestConfirmation({
    title: `确认删除《${title}》？`,
    message: '书籍的关联记录与生成历史将被删除。原始视频、素材文件和工作目录都会保留。',
    confirmLabel: '确认删除书籍',
    destructive: true,
  }, returnFocusId)
}
