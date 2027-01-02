<script setup lang="ts">
import { onBeforeUnmount, ref, useId, watch } from 'vue'

defineOptions({ name: 'PageLoading' })

const uid = useId()

const props = withDefaults(defineProps<{
  open: boolean
  label?: string
  delay?: number
}>(), {
  label: '正在加载…',
  delay: 150,
})

const visible = ref(false)
let timer: ReturnType<typeof globalThis.setTimeout> | undefined

watch(() => props.open, (open) => {
  if (timer !== undefined) {
    globalThis.clearTimeout(timer)
    timer = undefined
  }
  if (!open) {
    visible.value = false
    return
  }
  if (props.delay <= 0) {
    visible.value = true
    return
  }
  timer = globalThis.setTimeout(() => {
    timer = undefined
    visible.value = true
  }, props.delay)
}, { immediate: true })

onBeforeUnmount(() => {
  if (timer !== undefined) globalThis.clearTimeout(timer)
})
</script>

<template>
  <Transition name="shuyin-loading">
    <div
      v-if="visible"
      data-slot="page-loading"
      class="page-loading flex min-h-[min(56vh,460px)] w-full select-none flex-col items-center justify-center rounded-lg border border-border/70 px-6 py-12"
      role="status"
      aria-live="polite"
      aria-busy="true"
    >
      <div class="relative mb-5 grid size-[96px] place-items-center">
        <span
          class="shuyin-halo pointer-events-none absolute inset-0 rounded-[24px] border border-primary/25"
          aria-hidden="true"
        />
        <svg
          class="relative size-[72px] drop-shadow-[0_12px_28px_rgba(0,0,0,0.28)]"
          viewBox="0 0 512 512"
          fill="none"
          aria-hidden="true"
        >
          <defs>
            <linearGradient
              :id="`shuyin-loading-surface-${uid}`"
              x1="48"
              y1="32"
              x2="464"
              y2="496"
              gradientUnits="userSpaceOnUse"
            >
              <stop stop-color="#163544" />
              <stop
                offset="1"
                stop-color="#0B1224"
              />
            </linearGradient>
            <linearGradient
              :id="`shuyin-loading-page-${uid}`"
              x1="112"
              y1="144"
              x2="232"
              y2="370"
              gradientUnits="userSpaceOnUse"
            >
              <stop stop-color="#F1FFF9" />
              <stop
                offset="1"
                stop-color="#B9F7E5"
              />
            </linearGradient>
            <linearGradient
              :id="`shuyin-loading-fold-${uid}`"
              x1="264"
              y1="128"
              x2="400"
              y2="372"
              gradientUnits="userSpaceOnUse"
            >
              <stop stop-color="#42EFAD" />
              <stop
                offset="1"
                stop-color="#39D9F5"
              />
            </linearGradient>
            <linearGradient
              :id="`shuyin-loading-leaf-${uid}`"
              x1="126"
              y1="142"
              x2="250"
              y2="368"
              gradientUnits="userSpaceOnUse"
            >
              <stop
                stop-color="#F6FFFC"
                stop-opacity="0.92"
              />
              <stop
                offset="1"
                stop-color="#42EFAD"
                stop-opacity="0.58"
              />
            </linearGradient>
          </defs>
          <rect
            x="2"
            y="2"
            width="508"
            height="508"
            rx="110"
            :fill="`url(#shuyin-loading-surface-${uid})`"
            stroke="#28505C"
            stroke-width="4"
          />
          <path
            d="M116 134C160 134 199 150 232 178V370C198 344 158 330 116 330C109 330 104 325 104 318V146C104 139 109 134 116 134Z"
            :fill="`url(#shuyin-loading-page-${uid})`"
          />
          <path
            class="shuyin-fold"
            fill-rule="evenodd"
            d="M264 136C264 125 277 119 286 126L414 236C424 244 424 260 414 268L286 378C277 385 264 379 264 368V136ZM304 208V296L360 252L304 208Z"
            :fill="`url(#shuyin-loading-fold-${uid})`"
          />
          <path
            class="shuyin-leaf"
            d="M126 140C168 140 206 156 238 184V368C206 342 168 328 126 328C119 328 114 323 114 316V152C114 145 119 140 126 140Z"
            :fill="`url(#shuyin-loading-leaf-${uid})`"
          />
        </svg>
      </div>

      <div class="mb-4 flex items-center gap-2">
        <span class="text-lg font-bold tracking-tight text-heading">书引</span>
        <span class="rounded border border-[var(--active-border)] bg-accent px-1.5 py-0.5 font-mono text-[10px] leading-none font-semibold text-primary">AI</span>
      </div>

      <div
        class="relative mb-4 h-0.5 w-32 overflow-hidden rounded-full bg-border"
        aria-hidden="true"
      >
        <span class="shuyin-beam absolute inset-y-0 left-0 w-16 rounded-full" />
      </div>

      <p class="m-0 text-sm font-medium text-foreground/85">
        {{ label }}
      </p>
      <p class="mt-1.5 mb-0 text-xs text-muted-foreground/75">
        让阅读，成为创作。
      </p>
    </div>
  </Transition>
</template>

<style scoped>
.page-loading {
  background:
    radial-gradient(circle at 50% 42%, color-mix(in srgb, var(--primary) 8%, transparent), transparent 56%),
    var(--panel-surface);
}
.shuyin-halo {
  animation: shuyin-halo 2.2s ease-in-out infinite;
}
.shuyin-leaf {
  transform-box: view-box;
  transform-origin: 248px 252px;
  animation: shuyin-leaf-turn 1.8s cubic-bezier(0.45, 0, 0.25, 1) infinite;
}
.shuyin-fold {
  transform-box: fill-box;
  transform-origin: 18% 50%;
  animation: shuyin-fold-pulse 1.8s cubic-bezier(0.45, 0, 0.25, 1) infinite;
}
.shuyin-beam {
  background: linear-gradient(90deg, transparent, var(--primary), var(--info), transparent);
  animation: shuyin-beam-glide 1.5s ease-in-out infinite;
}
.shuyin-loading-enter-active,
.shuyin-loading-leave-active {
  transition: opacity 180ms ease;
}
.shuyin-loading-enter-from,
.shuyin-loading-leave-to {
  opacity: 0;
}
@keyframes shuyin-leaf-turn {
  0% { transform: scaleX(1); opacity: 0; }
  14% { transform: scaleX(0.96); opacity: 0.92; }
  52% { transform: scaleX(-0.92); opacity: 0.72; }
  74% { transform: scaleX(-1); opacity: 0; }
  100% { transform: scaleX(-1); opacity: 0; }
}
@keyframes shuyin-fold-pulse {
  0%, 42% { transform: scale(1); filter: brightness(1); }
  60% { transform: scale(1.035); filter: brightness(1.16); }
  82%, 100% { transform: scale(1); filter: brightness(1); }
}
@keyframes shuyin-halo {
  0%, 100% { transform: scale(0.94); opacity: 0.35; }
  50% { transform: scale(1.06); opacity: 0.72; }
}
@keyframes shuyin-beam-glide {
  0% { transform: translateX(-100%); }
  100% { transform: translateX(220%); }
}
@media (prefers-reduced-transparency: reduce) {
  .page-loading { background: var(--card); }
}
@media (prefers-reduced-motion: reduce) {
  .shuyin-halo,
  .shuyin-leaf,
  .shuyin-fold,
  .shuyin-beam,
  .shuyin-loading-enter-active,
  .shuyin-loading-leave-active {
    animation: none;
    transition: none;
  }
  .shuyin-leaf { opacity: 0; }
  .shuyin-beam { transform: translateX(50%); }
}
</style>
