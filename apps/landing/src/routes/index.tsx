import { CopyButton } from '@/components/CopyButton'
import grant from '../../../../lexicons/com/onquilt/grant.json?raw'
import { ShareArt } from '@/components/ShareArt'
import { useState } from 'react'
import { createFileRoute, Link } from '@tanstack/react-router'
import { ArrowRight, ArrowUpRight, Menu, X, Plus, BookOpen } from 'lucide-react'
import { HomeQuiltDemo } from '@/components/HomeQuiltDemo'
import { QuiltMark } from '@/components/QuiltMark'

export const Route = createFileRoute('/')({ component: LandingPage })

const layers = [
  [
    'Device identity',
    'ML-DSA-65',
    'Each device derives an IPv6 address from its public key. It keeps that address across home, work and community networks.',
  ],
  [
    'Peer connections',
    'Iroh QUIC',
    'Peers try a direct connection with hybrid post-quantum key exchange. If that fails, they can use the destination’s relay, even when they use different providers.',
  ],
  [
    'People and groups',
    'AT Protocol',
    'A handle resolves to a portable identity. Private Spaces hold access rules for families, communities and organizations.',
  ],
  [
    'One-way access',
    'Stateful filtering',
    'A grant lets someone initiate connections to specific ports. The service can respond, but it can’t use that grant to start a connection back.',
  ],
  [
    'Public websites',
    'quilt-edge',
    'A gateway can forward encrypted traffic to a site you host. The TLS private key stays on your device.',
  ],
]

type CodeTab = 'hujson' | 'lexicon' | 'cli'

const CODE_SNIPPETS: Record<CodeTab, { label: string; content: string }> = {
  hujson: {
    label: 'policy.hujson',
    content: `// Declarative Quilt ACL — synced privately via ATProto Spaces
{
  "groups": {
    "group:family": [
      "did:plc:mom7q2...bsky",
      "did:plc:alex91...bsky"
    ]
  },
  "tags": { "tag:home-media": ["nas"] },
  "grants": [
    {
      // One-way by default: family reaches Immich only
      "src": ["group:family"],
      "dst": ["tag:home-media"],
      "ip": ["tcp:2283"],
      "direction": "one-way"
    },
    {
      // Time-boxed spare key for a weekend guest
      "src": ["did:plc:sam4x8...bsky"],
      "dst": ["studio-printer"],
      "ip": ["tcp:631"],
      "expiresAt": "2026-12-13T23:00:00Z"
    }
  ]
}`,
  },
  lexicon: {
    label: 'com.onquilt.grant',
    content: grant,
  },
  cli: {
    label: 'quilt status',
    content: `$ quilt status
IDENTITY   did:plc:frank88...onquilt (ML-DSA-65 verified)
ADDRESS    fd71:4a9c:81e2:0b30::1/128
TRANSPORT  iroh-quic · X25519MLKEM768 · relay=auto (us-east)
SPACE      at:space/did:plc:frank88/com.onquilt.space.personal/self (synced 2s ago)

PEER                     ADDRESS                   PATH       CONNTRACK
mom-ipad.quilt           fd71:9b12:04c1:aa02::1    direct 14ms 1-way allow (tcp/2283)
sam-laptop.quilt         fd71:3e80:77d4:11f0::1    relay  28ms 1-way allow (tcp/631)
edge.maya.onquilt.com    fd71:c204:55a9:fe01::1    direct 19ms TLS-ALPN-01 passthrough`,
  },
}

function renderCodeLines(code: string, tab: CodeTab) {
  return code.split('\n').map((line, i) => {
    const trimmed = line.trimStart()
    if (trimmed.startsWith('//')) {
      return (
        <div key={i} className="text-[#91a6be]">
          {line}
        </div>
      )
    }
    if (tab === 'cli') {
      if (trimmed.startsWith('$ ')) {
        return (
          <div key={i} className="font-semibold text-[#FFD447]">
            {line}
          </div>
        )
      }
      if (trimmed.startsWith('PEER ')) {
        return (
          <div key={i} className="text-[#91a6be]">
            {line}
          </div>
        )
      }
      if (/^(IDENTITY|ADDRESS|TRANSPORT|SPACE)/.test(trimmed)) {
        const idx = line.indexOf('  ')
        return (
          <div key={i}>
            <span className="text-[#38A1FF]">{line.slice(0, idx)}</span>
            <span className="text-[#E2E8F0]">{line.slice(idx)}</span>
          </div>
        )
      }
      return (
        <div key={i} className="text-[#22D3A6]">
          {line}
        </div>
      )
    }

    // Lightweight JSON / HuJSON highlighting
    const match = line.match(/^(\s*)"([^"]+)"(:)(.*)$/)
    if (match) {
      const [, indent, key, colon, rest] = match
      return (
        <div key={i}>
          <span>{indent}</span>
          <span className="text-[#7DD3FC]">"{key}"</span>
          <span className="text-[#91a6be]">{colon}</span>
          <span
            className={rest.includes('"') ? 'text-[#22D3A6]' : 'text-[#FFD447]'}
          >
            {rest}
          </span>
        </div>
      )
    }

    return (
      <div
        key={i}
        className={
          trimmed.startsWith('"') ? 'text-[#22D3A6]' : 'text-[#94A3B8]'
        }
      >
        {line || ' '}
      </div>
    )
  })
}

function Protocol() {
  const [activeTab, setActiveTab] = useState<CodeTab>('hujson')
  const snippet = CODE_SNIPPETS[activeTab]
  return (
    <section id="protocol">
      <div className="wrap">
        <div className="kicker">Open protocol · Draft v0.1</div>
        <h2>Under the hood</h2>
        <div className="architecture">
          <div>
            {layers.map(([title, tech, body], i) => (
              <details key={title} open={i === 0}>
                <summary>
                  <small>0{i + 1}</small>
                  {title}
                  <span>{tech}</span>
                  <Plus size={17} />
                </summary>
                <p>{body}</p>
              </details>
            ))}
          </div>
          <div className="editor">
            <div className="tabs">
              {(Object.keys(CODE_SNIPPETS) as CodeTab[]).map((key) => (
                <button
                  key={key}
                  aria-pressed={key === activeTab}
                  onClick={() => setActiveTab(key)}
                >
                  {CODE_SNIPPETS[key].label}
                </button>
              ))}
              <CopyButton key={activeTab} label="Copy" text={snippet.content} />
            </div>
            <pre key={activeTab} tabIndex={0}>
              {renderCodeLines(snippet.content, activeTab)}
            </pre>
          </div>
        </div>
        <div className="references">
          <Link to="/spec">
            Protocol specification <ArrowUpRight />
          </Link>
          <a href="/lexicons/com/onquilt/">
            All 15 lexicons <ArrowUpRight />
          </a>
          <a href="/spec/spec.md">
            Markdown source <ArrowUpRight />
          </a>
        </div>
      </div>
    </section>
  )
}

function Sky() {
  return (
    <div className="sky" aria-hidden="true">
      <img className="cloud west" src="/cloud.svg" alt="" />
      <img className="cloud east" src="/cloud.svg" alt="" />
      <img className="cloud north" src="/cloud.svg" alt="" />
      <svg className="birds" viewBox="0 0 200 100" fill="#16476e">
        <path id="bird" d="M0 0Q9 -2 15 6Q20 -1 33 1Q19 3 15 10Q10 3 0 0" />
        <use href="#bird" transform="translate(53 27) rotate(-12) scale(.8)" />
        <use href="#bird" transform="translate(14 50) rotate(12) scale(.57)" />
      </svg>
      <img className="kite" src="/kite.svg" alt="" />
      <img className="coast" src="/coast.svg" alt="" />
    </div>
  )
}

function LandingPage() {
  const [open, setOpen] = useState(false)
  return (
    <main id="top">
      <div className="hero">
        <Sky />
        <header className="wrap masthead">
          <a href="#top" className="brand">
            <QuiltMark />
            Quilt
          </a>
          <nav
            id="navigation"
            className={open ? 'expanded' : ''}
            onClick={() => setOpen(false)}
          >
            <a href="#human">How it works</a>
            <a href="#demo">Interactive demo</a>
            <a href="#protocol">Protocol</a>
          </nav>
          <Link className="specLink" to="/spec">
            Read the spec <ArrowUpRight size={17} />
          </Link>
          <button
            className="menu"
            aria-label="Toggle navigation"
            aria-expanded={open}
            aria-controls="navigation"
            onClick={() => setOpen(!open)}
          >
            {open ? <X /> : <Menu />}
          </button>
        </header>
        <div className="wrap intro">
          <h1>
            A private internet
            <br />
            <em>for people you trust.</em>
          </h1>
          <p>
            Share a photo library, a printer, or an app from home. Choose who
            gets access. Everything else stays private.
          </p>
          <div className="actions">
            <a className="primary" href="#demo">
              Try the demo <ArrowRight size={19} />
            </a>
            <Link to="/spec">
              <BookOpen size={18} /> Explore the spec
            </Link>
          </div>
        </div>
      </div>

      <section className="wrap" id="human">
        <div className="kicker">How it works</div>
        <h2>Like lending a spare key.</h2>
        <div className="steps">
          {[
            [
              'Pick one service',
              'Keep your family album on your own server. Share just the photo app while the rest of your network stays hidden.',
            ],
            [
              'Choose who gets access',
              'Share with a person by handle, or choose a community role and let the community manage who holds it.',
            ],
            [
              'Set a time limit',
              'Give a friend the printer for the weekend. Their key expires automatically, or you can turn it off early.',
            ],
          ].map(([title, body], i) => (
            <article key={title}>
              <span>0{i + 1}</span>
              <ShareArt index={i} />
              <h3>{title}</h3>
              <p>{body}</p>
            </article>
          ))}
        </div>
      </section>
      <section id="demo">
        <div className="wrap">
          <div className="kicker">Interactive demo</div>
          <h2>Who has access?</h2>
          <p>
            Try turning off Sam’s printer key. The other shares stay as they
            are.
          </p>
          <HomeQuiltDemo />
        </div>
      </section>
      <Protocol />
      <footer className="wrap">
        <a href="#top" className="brand">
          <QuiltMark />
          Quilt
        </a>
        <a href="#top">Back to top ↑</a>
      </footer>
    </main>
  )
}
