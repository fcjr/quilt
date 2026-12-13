// The butterfly folds along its center seam. It occupies the kite's viewBox
// so the switch can exchange the two without moving the landscape.
export function NightFlight() {
  return (
    <svg className="nightFlight" viewBox="0 0 620 640" fill="none">
      <defs>
        <path
          id="quilt-star"
          d="M0-14Q2-2 12 0Q2 2 0 14Q-2 2-12 0Q-2-2 0-14Z"
          fill="#fff2ab"
        />
        <g id="quilt-wing">
          <path
            d="M0 8 Q43-98 137-149 L202-161 Q221-162 217-139 L188-30 Q176 3 103 9 Q190 24 162 78 L119 126 Q75 155 32 95 Z"
            fill="#529cff"
          />
          <path d="M0 8 Q43-98 137-149 L121-67Z" fill="#97ebff" />
          <path d="M0 8 121-67 104 8Z" fill="#1a60eb" />
          <path d="M0 8 70-35 58 9Z" fill="#5dc4ff" />
          <path
            d="M121-67 137-149 202-161Q221-162 217-139L208-105Z"
            fill="#487dff"
          />
          <path d="M137-149 171-112 121-67Z" fill="#ffb746" />
          <path d="M171-112 202-161 137-149Z" fill="#ff825f" />
          <path d="M121-67 208-105 188-30 Q176 3 103 9Z" fill="#1849cb" />
          <path d="M121-67 208-105 188-30Z" fill="#63caff" />
          <path d="M121-67 166-86 153-49Z" fill="#fff2ba" />
          <path d="M103 9 153-49 188-30 Q176 3 103 9Z" fill="#356dfa" />
          <path
            d="M0 8 103 9 Q190 24 162 78 L119 126 Q75 155 32 95Z"
            fill="#9171ff"
          />
          <path d="M0 8 103 9 66 64Z" fill="#ffbc54" />
          <path d="M0 8 66 64 32 95Z" fill="#ffeaa8" />
          <path d="M66 64 103 9 162 78Z" fill="#ff825f" />
          <path d="M66 64 162 78 119 126Z" fill="#5dbfff" />
          <path d="M66 64 119 126 Q75 155 32 95Z" fill="#2656dc" />
          <path
            d="M0 8 121-67 137-149M121-67 208-105M103 9 121-67 188-30M0 8 103 9 66 64 162 78M32 95 66 64 119 126"
            stroke="#fff6ce"
            strokeWidth="1.6"
            strokeDasharray="4 5"
          />
          <path
            d="M0 8 Q43-98 137-149 L202-161 Q221-162 217-139 L188-30 Q176 3 103 9 Q190 24 162 78 L119 126 Q75 155 32 95Z"
            stroke="#d2f7ff"
            strokeWidth="2"
          />
          <use href="#quilt-star" transform="translate(92 -20) scale(1.25)" />
          <use href="#quilt-star" transform="translate(81 99) scale(.85)" />
          <path d="M0-15 Q11-67 41-76" stroke="#ffdf80" strokeWidth="3" />
          <circle cx="41" cy="-76" r="4.5" fill="#fff1af" />
        </g>
      </defs>
      <path
        className="flightTrail"
        d="M19 599C245 563 202 349 324 431S97 568 143 433C182 315 329 438 357 243"
        stroke="#ffdf8e"
        strokeDasharray="3 9"
        strokeWidth="2.6"
        strokeLinecap="round"
      />
      <use href="#quilt-star" transform="translate(112 561)" />
      <use href="#quilt-star" transform="translate(328 435) scale(.8)" />
      <use href="#quilt-star" transform="translate(146 426) scale(.65)" />
      <use href="#quilt-star" transform="translate(584 226) scale(.86)" />
      <use href="#quilt-star" transform="translate(492 41) scale(.76)" />
      <g transform="translate(363 223) rotate(16)">
        <g className="wings">
          <use href="#quilt-wing" />
          <use href="#quilt-wing" transform="scale(-1 1)" />
        </g>
        <path d="M0-27Q17-5 0 56Q-17-5 0-27Z" fill="#fff1b3" />
        <use href="#quilt-star" transform="scale(1.3)" />
      </g>
    </svg>
  )
}
