const pictures = [
  <g transform="rotate(-9 62 45)">
    <path fill="#ffc133" d="M8 14h88v68H8z" />
    <path fill="#125bde" d="M18 8h90v68H18z" />
    <path fill="#b2dfff" d="M24 14h78v49H24z" />
    <circle fill="#fff8cf" cx="80" cy="30" r="10" />
    <path fill="#377353" d="M24 51 48 30 78 63H24Z" />
    <path fill="#94b743" d="M44 63 77 40 102 56V63Z" />
  </g>,
  <g transform="rotate(8 62 45)">
    <path fill="#0859e8" d="M12 32 59 3 108 32V79H12Z" />
    <path fill="#fff1cf" d="M30 12H90V61H30Z" />
    <path fill="#ff7c39" d="M12 32 60 59 108 32V79H12Z" />
    <path fill="#f55330" d="M12 79 60 46 108 79Z" />
    <path fill="#0859e8" d="M60 16 73 29 60 42 47 29Z" />
    <path fill="#ffbe20" d="M60 16V29H47Z" />
  </g>,
  <g transform="rotate(12 60 45)">
    <circle cx="64" cy="45" r="39" fill="#ffb71a" />
    <circle cx="60" cy="45" r="39" fill="#075ae5" />
    <circle cx="60" cy="45" r="32" fill="#fff4d9" />
    <path stroke="#102c50" strokeWidth="5" d="M60 20V45L80 51" />
    <path stroke="#f75328" strokeWidth="2" d="M60 45 42 60" />
    <circle cx="60" cy="45" r="5" fill="#f75328" />
  </g>,
]

export function ShareArt({ index }: { index: number }) {
  return (
    <svg width="112" viewBox="0 0 120 94" aria-hidden="true">
      {pictures[index]}
    </svg>
  )
}
