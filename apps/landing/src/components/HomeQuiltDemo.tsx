import { CopyButton } from './CopyButton'
import { useState } from 'react'
import {
  Image,
  Printer,
  Globe,
  LockKeyhole,
  Terminal,
  ShieldCheck,
} from 'lucide-react'

const services = [
  {
    name: 'Studio printer',
    icon: Printer,
    audience: '@sam.bsky.social',
    title: 'Sam can print until Sunday.',
    description:
      'Sam can send a document to the studio printer until 6 pm. Your photos and other devices stay hidden.',
    address: 'fd71:4a9c:81e2:0b30::24',
    port: 631,
    path: 'Relay · 28 ms',
    record: 'grant',
  },
  {
    name: 'Living room photos',
    icon: Image,
    audience: 'Family · 4 people',
    title: 'Only family can see the album.',
    description:
      'Four people can open the photo app from anywhere. The originals stay on your home server.',
    address: 'fd73:4a9c:81e2:0b30::10',
    port: 2283,
    path: 'Direct · 14 ms',
    record: 'grant',
  },
  {
    name: 'Weekend Notes',
    icon: Globe,
    audience: 'Public website',
    title: 'Anyone can read your blog.',
    description:
      'A community gateway forwards visitors to notes.frank.onquilt.com. Your home server handles the encrypted connection.',
    address: 'fd71:4a9c:81e2:0b30::44',
    port: 443,
    path: 'Gateway · 19 ms',
    record: 'ingress',
  },
]

export function HomeQuiltDemo() {
  const [index, select] = useState(0)
  const [paused, pause] = useState(false)
  const [inspect, setInspect] = useState(false)
  const service = services[index]
  const blocked = index === 0 && paused
  const rule = {
    Record: 'com.onquilt.' + service.record,
    Target: service.address,
    Port: 'tcp/' + service.port,
    Path: blocked ? 'Disconnected' : service.path,
    Policy: blocked
      ? 'DROP'
      : index === 2
        ? 'TLS passthrough'
        : 'ALLOW · one-way',
  }
  return (
    <div className="demo">
      <div className="bar">
        <span>
          <LockKeyhole size={15} /> home.quilt
        </span>
        <button aria-pressed={inspect} onClick={() => setInspect(!inspect)}>
          <Terminal size={16} />
          {inspect ? 'Show overview' : 'Inspect rules'}
        </button>
      </div>
      <div className="services">
        <div>
          {services.map(({ name, icon: Icon, audience }, i) => (
            <button
              key={name}
              aria-pressed={index === i}
              onClick={() => select(i)}
            >
              <Icon size={22} />
              <span>
                {name}
                <small>{paused && i === 0 ? 'Access paused' : audience}</small>
              </span>
            </button>
          ))}
        </div>
        <div className="access" aria-live="polite">
          {inspect ? (
            <>
              <dl>
                {Object.entries(rule).map(([key, value]) => (
                  <div key={key}>
                    <dt>{key}</dt>
                    <dd>{value}</dd>
                  </div>
                ))}
              </dl>
              <CopyButton
                key={JSON.stringify(rule)}
                label="Copy JSON"
                text={JSON.stringify(rule, null, 2)}
              />
            </>
          ) : (
            <>
              <ShieldCheck size={30} />
              <h3>{blocked ? 'Sam’s key is paused.' : service.title}</h3>
              <p>
                {blocked
                  ? 'Sam can no longer reach the printer. Restore the key to let Sam print again.'
                  : service.description}
              </p>
            </>
          )}
          {index === 0 && (
            <button className="primary" onClick={() => pause(!paused)}>
              {paused ? 'Restore' : 'Pause'} Sam’s key
            </button>
          )}
        </div>
      </div>
    </div>
  )
}
