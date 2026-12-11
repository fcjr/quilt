import { useEffect, useRef, useState } from 'react'
import { createFileRoute, Link } from '@tanstack/react-router'
import {
  ArrowLeft,
  Check,
  ExternalLink,
  FileCode2,
  FileText,
  Link2,
} from 'lucide-react'
import { QuiltMark } from '@/components/QuiltMark'

export const Route = createFileRoute('/spec')({
  component: SpecPage,
})

function SpecPage() {
  const iframeRef = useRef<HTMLIFrameElement>(null)
  const [loaded, setLoaded] = useState(false)
  const [activeHash, setActiveHash] = useState(() =>
    typeof window !== 'undefined' ? window.location.hash : '',
  )
  const [copiedLink, setCopiedLink] = useState(false)
  const [initialSrc] = useState(() => {
    if (typeof window !== 'undefined' && window.location.hash) {
      return `/spec/document.html${window.location.hash}`
    }
    return '/spec/document.html'
  })

  useEffect(() => {
    const prevTitle = document.title
    document.title = 'Quilt Protocol Specification (v0.1) — onquilt.com'
    return () => {
      document.title = prevTitle
    }
  }, [])

  useEffect(() => {
    const iframe = iframeRef.current
    if (!iframe) return

    const bindBidirectionalSync = () => {
      try {
        const win = iframe.contentWindow
        if (!win) return

        const syncToParent = () => {
          const nextHash = win.location.hash
          setActiveHash(nextHash)
          if (nextHash !== window.location.hash) {
            window.history.replaceState(
              null,
              '',
              `${window.location.pathname}${nextHash}`,
            )
          }
        }

        const syncToIframe = () => {
          const parentHash = window.location.hash
          setActiveHash(parentHash)
          if (win.location.hash !== parentHash) {
            win.location.hash = parentHash
          }
        }

        win.addEventListener('hashchange', syncToParent)
        window.addEventListener('hashchange', syncToIframe)
        return () => {
          win.removeEventListener('hashchange', syncToParent)
          window.removeEventListener('hashchange', syncToIframe)
        }
      } catch {
        return undefined
      }
    }

    let cleanupSync: (() => void) | undefined
    const handleLoad = () => {
      setLoaded(true)
      cleanupSync?.()
      cleanupSync = bindBidirectionalSync()
    }

    iframe.addEventListener('load', handleLoad)
    return () => {
      iframe.removeEventListener('load', handleLoad)
      cleanupSync?.()
    }
  }, [])

  const handleCopyLink = () => {
    const url = `${window.location.origin}/spec/${activeHash}`
    navigator.clipboard?.writeText(url).catch(() => {})
    setCopiedLink(true)
    setTimeout(() => setCopiedLink(false), 1600)
  }

  return (
    <div className="flex h-dvh flex-col bg-[#091e37] text-[#F1F5F9]">
      {/* Skyloom Spec Chrome Header */}
      <header className="flex h-[54px] shrink-0 items-center justify-between gap-3 border-b border-[#1B355B] bg-[#091e37] px-4 sm:px-6">
        <div className="flex min-w-0 items-center gap-3">
          <Link
            to="/"
            aria-label="Quilt home"
            className="inline-flex shrink-0 items-center gap-2 rounded-full border border-[#1E3A5F] bg-[#0F213B] px-3 py-1.5 text-xs font-semibold text-[#E2E8F0] transition hover:border-[#38A1FF] hover:text-white"
          >
            <ArrowLeft className="h-3.5 w-3.5 text-[#38A1FF]" />
            <QuiltMark className="h-5 w-5" />
            <span className="hidden sm:inline">Quilt</span>
          </Link>

          <div className="flex min-w-0 items-center gap-2">
            <span className="truncate font-mono text-xs font-semibold text-white sm:text-sm">
              <span className="hidden sm:inline">Protocol Specification</span>
              <span className="sm:hidden">v0.1</span>
            </span>
            <span className="hidden shrink-0 rounded-full border border-[#22D3A6]/30 bg-[#22D3A6]/10 px-2 py-0.5 font-mono text-[10px] font-medium text-[#22D3A6] md:inline-block">
              v0.1 · W3C ReSpec
            </span>
            {activeHash && (
              <span className="hidden max-w-[220px] truncate rounded-md border border-[#1E3A5F] bg-[#0F213B] px-2 py-0.5 font-mono text-[10px] text-[#38A1FF] lg:inline-block">
                {activeHash}
              </span>
            )}
          </div>
        </div>

        <nav className="flex shrink-0 items-center gap-1.5 sm:gap-2">
          <button
            type="button"
            onClick={handleCopyLink}
            title="Copy link to current section"
            className="inline-flex items-center gap-1.5 rounded-lg border border-[#1E3A5F] bg-[#0F213B] px-2.5 py-1.5 font-mono text-[11px] text-[#CBD5E1] transition hover:border-[#38A1FF] hover:text-white"
          >
            {copiedLink ? (
              <>
                <Check className="h-3.5 w-3.5 text-[#22D3A6]" />
                <span className="hidden sm:inline text-[#22D3A6]">Copied</span>
              </>
            ) : (
              <>
                <Link2 className="h-3.5 w-3.5 text-[#38A1FF]" />
                <span className="hidden md:inline">Copy link</span>
              </>
            )}
          </button>
          <a
            aria-label="Lexicons"
            href="/lexicons/com/onquilt/"
            target="_blank"
            rel="noreferrer"
            className="inline-flex items-center gap-1.5 rounded-lg border border-[#1E3A5F] bg-[#0F213B] px-2.5 py-1.5 font-mono text-[11px] text-[#CBD5E1] transition hover:border-[#38A1FF] hover:text-white"
          >
            <FileCode2 className="h-3.5 w-3.5 text-[#22D3A6]" />
            <span className="hidden sm:inline">Lexicons</span>
            <span className="text-[#64748B]">(15)</span>
          </a>
          <a
            aria-label="Markdown source"
            href="/spec/spec.md"
            target="_blank"
            rel="noreferrer"
            className="inline-flex items-center gap-1.5 rounded-lg border border-[#1E3A5F] bg-[#0F213B] px-2.5 py-1.5 font-mono text-[11px] text-[#CBD5E1] transition hover:border-[#38A1FF] hover:text-white"
          >
            <FileText className="h-3.5 w-3.5 text-[#FFD447]" />
            <span className="hidden sm:inline">spec.md</span>
          </a>
          <a
            aria-label="Standalone specification"
            href={`/spec/document.html${activeHash}`}
            target="_blank"
            rel="noreferrer"
            className="inline-flex items-center gap-1 rounded-lg bg-[#075ae5] px-2.5 py-1.5 font-mono text-[11px] font-medium text-white transition hover:bg-[#38A1FF]"
          >
            <span className="hidden sm:inline">Standalone</span>
            <ExternalLink className="h-3.5 w-3.5" />
          </a>
        </nav>
      </header>

      {/* Embedded W3C ReSpec Frame */}
      <div className="relative flex-1 bg-white">
        {!loaded && (
          <div className="pointer-events-none absolute inset-0 flex flex-col items-center justify-center gap-3 bg-[#FAF8F0] text-[#475569]">
            <QuiltMark className="h-10 w-10 animate-pulse" />
            <p className="font-mono text-xs">
              Rendering W3C ReSpec from docs/spec.md…
            </p>
          </div>
        )}
        <iframe
          ref={iframeRef}
          src={initialSrc}
          title="Quilt Protocol Specification (W3C ReSpec)"
          className="h-full w-full border-0 bg-white"
        />
      </div>
    </div>
  )
}
