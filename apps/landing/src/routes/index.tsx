import { CopyButton } from '@/components/CopyButton'
import grant from '../../../../lexicons/com/onquilt/grant.json?raw'
import { NightFlight } from '@/components/NightFlight'
import { ShareArt } from '@/components/ShareArt'
import { useState } from 'react'
import { createFileRoute, Link } from '@tanstack/react-router'
import {
  ArrowRight,
  ArrowUpRight,
  Menu,
  X,
  Plus,
  BookOpen,
  AtSign,
} from 'lucide-react'
import { HomeQuiltDemo } from '@/components/HomeQuiltDemo'
import { QuiltMark } from '@/components/QuiltMark'

export const Route = createFileRoute('/')({ component: LandingPage })

const plainSteps = [
  [
    'Pick the photo app',
    'Run Quilt on your home server and select the photo app. Your family can browse the album while your printer and other apps stay private.',
  ],
  [
    'Choose who can look',
    'Choose a friend by handle, or share once with the Family role in your community. Anyone added to that role can see the album.',
  ],
  [
    'Open it from anywhere',
    'Your family opens the album through Quilt. Devices connect directly when possible. If they need a relay, the photos stay encrypted in transit.',
  ],
]

const atprotoSteps = [
  [
    'Publish a private listing',
    'Your host binds a service ID to the photo app. An encrypted listing syncs through an ATProto Space on your PDS. The photos stay on the host.',
  ],
  [
    'Bind a grant to a DID',
    'Quilt resolves the handle and checks the pinned Quilt key. For the Family role, your signed grant identifies the Space instance, role ID and issuer.',
  ],
  [
    'Verify on every open',
    'The client proves control of its device key over Iroh QUIC. Your host checks the grant, role credential and known revocations before opening the photo app.',
  ],
]

const layers = [
  [
    'Do we need the same network?',
    'Peer connections',
    'You can use a friend’s printer and your own home server at the same time. Each device keeps its own network settings and relay. Neither of you has to switch networks or forward a router port.',
  ],
  [
    'What can a friend reach?',
    'One-way grants',
    'You choose a single app or a specific port. A friend can use what you shared. That permission gives them no way to browse your other devices or pass access along.',
  ],
  [
    'Who manages a group?',
    'Community roles',
    'You decide what a role can use. The community decides who holds that role. A coach can manage the Players roster without getting access to the game server.',
  ],
  [
    'How do I stop sharing?',
    'Access controls',
    'Set an end time or pause the share. Your host stops access when it receives the change. If a community removal cannot reach the host, the old credential can work until it expires, up to 24 hours.',
  ],
  [
    'Can a relay see my photos?',
    'Encryption',
    'The devices encrypt the connection end to end. A relay can observe when they connect and how much data passes through, but it can’t read the album.',
  ],
]

const atprotoLayers = [
  [
    'Portable identity',
    'Handle → DID',
    'A handle is the human-readable lookup. Quilt checks the DID and pins a separate root key that signs device certificates and grants. A handle change or PDS migration preserves the share when those identities stay the same.',
  ],
  [
    'Private records',
    'PDS · Spaces',
    'The proposed ATProto Spaces API carries encrypted listings and policy updates. The com.onquilt.* Lexicons describe their shape. A public repo, follow or Space read permission alone never authorizes a connection.',
  ],
  [
    'Role membership',
    'Attestations',
    'A Space authority signs a device-bound role credential. Hosts verify it locally, even during an issuer outage. Peers can relay signed revocations. An isolated host may miss a removal until expiry, up to 24 hours.',
  ],
  [
    'Endpoint discovery',
    'Nostr · Mainline',
    'If Space sync is down, a paired device can look up blinded, signed location updates through Nostr or the Mainline DHT. A relay change keeps the same device identity and permissions.',
  ],
  [
    'Encrypted transport',
    'Iroh · QUIC',
    'The PDS handles record sync. Iroh connects the endpoints directly or through the destination’s relay. Quilt binds ML-DSA-65 device proofs to a hybrid X25519MLKEM768 session before any app traffic flows.',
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
      // One-way access to a dedicated Immich listener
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

function Protocol({ atproto }: { atproto: boolean }) {
  const [activeTab, setActiveTab] = useState<CodeTab>('hujson')
  const snippet = CODE_SNIPPETS[activeTab]
  return (
    <section id="protocol">
      <div className="wrap">
        <div className="kicker">Open protocol · Draft v0.1</div>
        <h2>
          {atproto ? 'Inside the protocol.' : 'How sharing stays private.'}
        </h2>
        <div className="architecture">
          <div>
            {(atproto ? atprotoLayers : layers).map(
              ([title, tech, body], i) => (
                <details key={title} open={i === 0}>
                  <summary>
                    <small>0{i + 1}</small>
                    {title}
                    <span>{tech}</span>
                    <Plus size={17} />
                  </summary>
                  <p>{body}</p>
                </details>
              ),
            )}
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
      <div className="night">
        <div className="stars" />
        <svg className="constellation" viewBox="0 0 300 156" fill="none">
          <path
            d="M12 108 71 48 117 75 190 22 232 87 285 115"
            stroke="currentColor"
            strokeDasharray="4 5"
          />
          {[
            [12, 108],
            [71, 48],
            [117, 75],
            [190, 22],
            [232, 87],
            [285, 115],
          ].map(([x, y], i) => (
            <path
              key={x}
              transform={`translate(${x} ${y}) scale(${i % 2 ? 1 : 0.55})`}
              fill="currentColor"
              d="M0 -11Q1 -1 9 0Q1 1 0 11Q-1 1 -9 0Q-1 -1 0 -11"
            />
          ))}
        </svg>
        <div className="shootingStar" />
      </div>
      <img className="cloud west" src="/cloud.svg" alt="" />
      <img className="cloud east" src="/cloud.svg" alt="" />
      <img className="cloud north" src="/cloud.svg" alt="" />
      <svg className="birds" viewBox="0 0 200 100" fill="#16476e">
        <path id="bird" d="M0 0Q9 -2 15 6Q20 -1 33 1Q19 3 15 10Q10 3 0 0" />
        <use href="#bird" transform="translate(53 27) rotate(-12) scale(.8)" />
        <use href="#bird" transform="translate(14 50) rotate(12) scale(.57)" />
      </svg>
      <img className="kite" src="/kite.svg" alt="" />
      <NightFlight />
      <img className="coast" src="/coast.svg" alt="" />
    </div>
  )
}

function LandingPage() {
  const [open, setOpen] = useState(false)
  const [atproto, setAtproto] = useState(false)
  return (
    <main id="top" className={atproto ? 'atproto' : ''}>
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
          <div className="mastheadActions">
            <button
              className="modeSwitch"
              type="button"
              role="switch"
              aria-checked={atproto}
              onClick={() => {
                setAtproto(!atproto)
                setOpen(false)
              }}
            >
              ATProto mode
              <span className="switchTrack" aria-hidden="true">
                <span>
                  <AtSign size={15} strokeWidth={2.5} />
                </span>
              </span>
            </button>
            <Link className="specLink" to="/spec">
              Read the spec <ArrowUpRight size={17} />
            </Link>
          </div>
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
          <div aria-live="polite" aria-atomic="true">
            <div className="heroCopy">
              <h1>
                {atproto ? <span>A private layer</span> : 'A private internet'}
                <br />
                <em>
                  {atproto ? 'for the Atmosphere.' : 'for people you trust.'}
                </em>
              </h1>
              <p>
                {atproto
                  ? 'Share a private app with a DID or a Space role. Your PDS syncs encrypted records. Iroh carries the app traffic between devices.'
                  : 'Share one app from home with a friend or a whole community. Everyone stays on their own network. You decide who gets in and for how long.'}
              </p>
            </div>
          </div>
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
        <div className="kicker">
          {atproto ? 'ATProto mode · How it works' : 'How it works'}
        </div>
        <h2>{atproto ? 'From handle to host.' : 'Share your family album.'}</h2>
        <p className="exampleLead">
          {atproto
            ? 'Say you run a photo server. Your family can use the identities they already have on Bluesky. Even if someone changes their handle, the grant follows their DID.'
            : 'Keep the photos on your own server. Your family can see each new photo without a second upload, and you don’t have to change your router settings.'}
        </p>
        <div className="steps">
          {(atproto ? atprotoSteps : plainSteps).map(([title, body], i) => (
            <article key={title}>
              <span>0{i + 1}</span>
              <ShareArt index={i} atproto={atproto} />
              <h3>{title}</h3>
              <p>{body}</p>
            </article>
          ))}
        </div>
      </section>
      <section id="demo">
        <div className="wrap">
          <div className="kicker">
            {atproto ? 'Interactive demo · home.quilt' : 'Interactive demo'}
          </div>
          <h2>{atproto ? 'Which grant applies?' : 'Who has access?'}</h2>
          <p>
            {atproto
              ? 'Inspect the records, then pause Sam’s grant. The Family role keeps its own access.'
              : 'Pause Sam’s printer key, then check the family album. Each share has its own rules.'}
          </p>
          <HomeQuiltDemo atproto={atproto} />
        </div>
      </section>
      <Protocol atproto={atproto} />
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
