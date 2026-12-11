import { useState } from 'react'
import { Check, Copy } from 'lucide-react'

export function CopyButton({ text, label }: { text: string; label: string }) {
  const [status, setStatus] = useState('')
  async function copy() {
    try {
      await navigator.clipboard.writeText(text)
      setStatus('Copied')
    } catch {
      setStatus('Copy failed')
    }
    setTimeout(() => setStatus(''), 1800)
  }
  return (
    <button
      className="copy"
      title={label}
      aria-label={status || label}
      onClick={copy}
    >
      {status === 'Copied' ? <Check size={16} /> : <Copy size={16} />}
      <span aria-live="polite">{status || label}</span>
    </button>
  )
}
