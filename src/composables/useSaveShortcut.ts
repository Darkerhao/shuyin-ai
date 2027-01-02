import { onBeforeUnmount, onMounted } from 'vue'

export function useSaveShortcut(onSave: () => void | Promise<void>) {
  function handleKeydown(event: globalThis.KeyboardEvent) {
    if (!(event.ctrlKey || event.metaKey) || event.altKey || event.shiftKey || event.repeat || event.isComposing || event.keyCode === 229) return
    if (event.key.toLowerCase() !== 's') return
    event.preventDefault()
    if (globalThis.document.querySelector('[role="dialog"], [role="alertdialog"]')) return
    void onSave()
  }
  onMounted(() => globalThis.addEventListener('keydown', handleKeydown))
  onBeforeUnmount(() => globalThis.removeEventListener('keydown', handleKeydown))
}
