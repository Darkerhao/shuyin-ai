import { afterEach, describe, expect, it, vi } from 'vitest'
import { mount } from '@vue/test-utils'
import { toast } from 'vue-sonner'
import OperationFeedback from '../src/components/OperationFeedback.vue'
import { playVoiceReminder } from '../src/services/voiceReminders'

vi.mock('../src/services/voiceReminders', () => ({ playVoiceReminder: vi.fn() }))

afterEach(() => { vi.restoreAllMocks(); vi.clearAllMocks() })

it('speaks new errors and actionable warnings, but not initial history or ordinary messages', async () => {
  const wrapper = mount(OperationFeedback, { props: { error: '历史错误' } })
  expect(playVoiceReminder).not.toHaveBeenCalled()
  await wrapper.setProps({ error: '导出失败' })
  await wrapper.setProps({ error: '导出失败' })
  expect(playVoiceReminder).toHaveBeenCalledExactlyOnceWith('error')
  await wrapper.setProps({ error: '', message: '保存成功' })
  await wrapper.setProps({ message: '请核对账号', variant: 'warning' })
  expect(playVoiceReminder).toHaveBeenLastCalledWith('attention')
  expect(playVoiceReminder).toHaveBeenCalledTimes(2)
  await wrapper.setProps({ error: '导出失败' })
  expect(playVoiceReminder).toHaveBeenCalledTimes(3)
  wrapper.unmount()
})

it('never tries to speak failures of the voice reminder itself', async () => {
  const wrapper = mount(OperationFeedback, { props: { announce: false } })
  await wrapper.setProps({ error: '语音提醒未能播放' })
  expect(playVoiceReminder).not.toHaveBeenCalled()
  wrapper.unmount()
})

describe('unified operation notifications', () => {
  it('displays readable drive and network paths without changing notification props', () => {
    const success = vi.spyOn(toast, 'success').mockReturnValue('success-path')
    const error = vi.spyOn(toast, 'error').mockReturnValue('error-path')
    const message = String.raw`已导出：\\?\D:\书籍\封面.png；\\?\UNC\server\share\封面.png`
    const failure = String.raw`文件不可用：\\?\D:\书籍\音频.m4a`
    const wrapper = mount(OperationFeedback, { props: { message, error: failure } })
    expect(success).toHaveBeenCalledWith(String.raw`已导出：D:\书籍\封面.png；\\server\share\封面.png`, expect.any(Object))
    expect(error).toHaveBeenCalledWith(String.raw`文件不可用：D:\书籍\音频.m4a`, expect.any(Object))
    expect(wrapper.props()).toMatchObject({ message, error: failure })
    wrapper.unmount()
  })

  it('keeps errors until dismissed and clears the old error on retry', async () => {
    const error = vi.spyOn(toast, 'error').mockReturnValue('error-1')
    const dismiss = vi.spyOn(toast, 'dismiss').mockReturnValue('error-1')
    const wrapper = mount(OperationFeedback, { props: { error: '保存失败，草稿保留' } })
    expect(error).toHaveBeenCalledWith('保存失败，草稿保留', { duration: Infinity })
    expect(wrapper.text()).toBe('')
    await wrapper.setProps({ error: '' })
    expect(dismiss).toHaveBeenCalledWith('error-1')
    await wrapper.setProps({ error: '保存失败，草稿保留' })
    expect(error).toHaveBeenCalledTimes(2)
    wrapper.unmount()
  })

  it('shows success with a finite duration and wires manual dismissal', () => {
    const success = vi.spyOn(toast, 'success').mockReturnValue('success-1')
    const wrapper = mount(OperationFeedback, { props: { message: '已保存' } })
    expect(success).toHaveBeenCalledWith('已保存', expect.objectContaining({ duration: 5000 }))
    success.mock.calls[0]![1]!.onDismiss!({ id: 'success-1', title: '已保存' })
    expect(wrapper.emitted('dismiss')).toHaveLength(1)
    wrapper.unmount()
  })

  it('uses the same notification system for warnings and information', () => {
    const warning = vi.spyOn(toast, 'warning').mockReturnValue('warning-1')
    const info = vi.spyOn(toast, 'info').mockReturnValue('info-1')
    const first = mount(OperationFeedback, { props: { message: '请核对账号', variant: 'warning' } })
    const second = mount(OperationFeedback, { props: { message: '已打开浏览器', variant: 'info' } })
    expect(warning).toHaveBeenCalledWith('请核对账号', expect.objectContaining({ duration: 8000 }))
    expect(info).toHaveBeenCalledWith('已打开浏览器', expect.objectContaining({ duration: 5000 }))
    first.unmount(); second.unmount()
  })
})
