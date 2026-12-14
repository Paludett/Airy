// Wordmark "Airy" (#137): traço rosa→roxo, losango no pingo do i. Cores vêm de --marca-a/--marca-b.
export function Marca({ altura = 28 }: { altura?: number }) {
  return (
    <svg width={(altura * 56) / 32} height={altura} viewBox="0 0 56 32" role="img" aria-label="Airy">
      <defs>
        <linearGradient id="marca-g" x1="0" y1="0" x2="56" y2="32" gradientUnits="userSpaceOnUse">
          <stop offset="0" style={{ stopColor: "var(--marca-a)" }} />
          <stop offset="1" style={{ stopColor: "var(--marca-b)" }} />
        </linearGradient>
      </defs>
      <g transform="translate(4 0)" fill="none" stroke="url(#marca-g)" strokeWidth="2.6" strokeLinecap="round" strokeLinejoin="round">
        <path d="M2 27l6.5-18L15 27M4.8 21h7.4" />
        <path d="M22 15v12" />
        <path d="M30 27V15M30 19c.5-3.5 3-4.5 6-4" />
        <path d="M40 15l5 12M50 15l-5 12-2.5 5" />
        <path d="M22 5l3 3.3-3 3.3-3-3.3z" fill="url(#marca-g)" stroke="none" />
      </g>
    </svg>
  );
}
