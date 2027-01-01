import { watch, type Ref } from 'vue'
import { useRoute, type RouteLocationNormalized } from 'vue-router'

type ListPath = '/projects' | '/publishing'
declare module 'vue-router' {
  interface RouteMeta {
    sourceList?: { path: ListPath; fullPath: string; top: number }
    restoreTop?: number
  }
}

export function trackListReturn(to: RouteLocationNormalized, from: RouteLocationNormalized) {
  const source = from.meta.sourceList
  if (to.params.id) {
    if (from.path === '/projects' || from.path === '/publishing') {
      to.meta.sourceList = { path: from.path, fullPath: from.fullPath, top: globalThis.scrollY }
    } else if (from.params.id === to.params.id) to.meta.sourceList = source
  } else if (source?.fullPath === to.fullPath) to.meta.restoreTop = source.top
}

export function listReturn(path: ListPath) {
  const source = useRoute().meta.sourceList
  return source?.path === path ? source.fullPath : path
}

export function restoreListScroll(loaded: Ref<boolean>) {
  const route = useRoute()
  watch(loaded, ready => {
    if (ready && route.meta.restoreTop !== undefined) globalThis.scrollTo({ top: route.meta.restoreTop })
  }, { flush: 'post', once: true })
}
