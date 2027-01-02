export function preferredScrollBehavior(): globalThis.ScrollBehavior {
  return globalThis.matchMedia?.('(prefers-reduced-motion: reduce)').matches ? 'auto' : 'smooth'
}

export function revealInScroller(element: globalThis.HTMLElement | null | undefined) {
  const scroller = element?.parentElement
  if (!element || !scroller) return
  const item = element.getBoundingClientRect()
  const bounds = scroller.getBoundingClientRect()
  let delta = 0
  if (item.top < bounds.top) delta = item.top - bounds.top
  else if (item.bottom > bounds.bottom) delta = item.bottom - bounds.bottom
  if (!delta) return
  const top = scroller.scrollTop + delta
  if (typeof scroller.scrollTo === 'function') scroller.scrollTo({ top, behavior: preferredScrollBehavior() })
  else scroller.scrollTop = top
}
