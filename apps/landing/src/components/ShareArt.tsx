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

const diagrams = [
  <g transform="translate(60 46) rotate(-10)">
    <path d="M-35 17 0 0 35 17 0 34Z" fill="#385dce" />
    <path d="M-35 1 0-16 35 1 0 18Z" fill="#518cf8" />
    <path d="M-35-15 0-32 35-15 0 2Z" fill="#95eaff" />
    <path d="M0-26 4-18 15-15 4-12 0-5-4-12-15-15-4-18Z" fill="#3452b6" />
  </g>,
  <g transform="translate(60 46) rotate(12)">
    <rect
      x="-34"
      y="-24"
      width="68"
      height="48"
      rx="7"
      fill="#9778ff"
      stroke="#d9cbff"
      strokeWidth="2"
    />
    <circle cx="-14" cy="-6" r="7" fill="#f6eaff" />
    <path d="M-26 13 Q-24-2-14 0Q-4-2-2 13Z" fill="#f6eaff" />
    <path
      d="M7-8H23M7 2H17M7 12H21"
      stroke="#251d72"
      strokeWidth="4"
      strokeLinecap="round"
    />
  </g>,
  <g transform="translate(60 46) rotate(-8)">
    <path
      d="M0-34 28-22Q32 12 0 34Q-32 12-28-22Z"
      fill="#ffb34d"
      stroke="#ffebad"
      strokeWidth="2"
    />
    <path d="M0-34V34Q-32 12-28-22Z" fill="#ffe39c" />
    <path
      d="M-12-1-3 8 14-10"
      stroke="#3f2a82"
      strokeWidth="6"
      strokeLinecap="round"
      strokeLinejoin="round"
    />
  </g>,
]

export function ShareArt({
  index,
  atproto,
}: {
  index: number
  atproto: boolean
}) {
  return (
    <svg width="112" viewBox="0 0 120 94" aria-hidden="true">
      {atproto ? (
        <>
          <ellipse
            fill="none"
            cx="60"
            cy="46"
            rx="57"
            ry="23"
            transform="rotate(-24 60 46)"
            stroke="currentColor"
            strokeDasharray="3 4"
          />
          {diagrams[index]}
          <path
            fill="currentColor"
            d="m103 7 2 8 8 2-8 2-2 8-2-8-8-2 8-2ZM13 59l2 6 6 2-6 2-2 6-2-6-6-2 6-2Z"
          />
        </>
      ) : (
        pictures[index]
      )}
    </svg>
  )
}
