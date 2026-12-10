/** The app mark: a chip seen from above, pin 1 marked. Drawn inline so it needs no asset. */
export function AppMark() {
  return (
    <svg className="app-mark" width="20" height="20" viewBox="0 0 20 20" aria-hidden="true" focusable="false">
      <path
        d="M7.5 1.75v2.5M12.5 1.75v2.5M7.5 15.75v2.5M12.5 15.75v2.5M1.75 7.5h2.5M1.75 12.5h2.5M15.75 7.5h2.5M15.75 12.5h2.5"
        stroke="currentColor"
        strokeWidth="1.5"
        strokeLinecap="round"
      />
      <rect x="4.25" y="4.25" width="11.5" height="11.5" rx="2.5" fill="currentColor" />
      <circle className="app-mark-notch" cx="7.75" cy="7.75" r="1.25" />
    </svg>
  );
}
