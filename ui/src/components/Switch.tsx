interface SwitchProps {
  checked: boolean;
  onChange(checked: boolean): void;
  label: string;
  /**
   * Unavailable for now, for example while a scan runs. Uses aria-disabled rather than
   * disabled, so a switch that has keyboard focus keeps it.
   */
  disabled?: boolean;
}

/** An on/off setting that applies at once. The whole label is the control. */
export function Switch({ checked, onChange, label, disabled = false }: SwitchProps) {
  return (
    <button
      type="button"
      role="switch"
      aria-checked={checked}
      aria-disabled={disabled || undefined}
      className="switch"
      onClick={() => {
        if (!disabled) onChange(!checked);
      }}
    >
      <span className="switch-track" aria-hidden="true">
        <span className="switch-thumb" />
      </span>
      {label}
    </button>
  );
}
