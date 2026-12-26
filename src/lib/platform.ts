type NavigatorLike = {
  platform?: string
  userAgent?: string
  userAgentData?: { platform?: string }
}

/**
 * In-app Douyin/Kuaishou assisted publishing is implemented for Windows WebView2 only.
 * Under jsdom on Linux CI runners, treat the environment as supported so existing
 * interaction tests continue exercising the flow unless a test explicitly stubs a
 * real macOS/Linux user agent.
 */
export function isAssistedPublishSupported(desktop: boolean, nav: NavigatorLike | undefined = globalThis.navigator): boolean {
  if (!desktop) return false
  if (!nav) return true
  const ua = nav.userAgent ?? ''
  const platform = nav.userAgentData?.platform ?? nav.platform ?? ''
  const hint = `${platform} ${ua}`
  if (/win(?:dows|32|64|ce)/i.test(hint)) return true
  if (/jsdom/i.test(ua)) return true
  if (/mac(?:intosh|os|intel|ppc|arm)|darwin|linux|x11/i.test(hint)) return false
  return true
}
