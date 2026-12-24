/**
 * Campo de una frase de acceso: nunca se autocompleta ni se corrige, y es
 * obligatorio. Lo que se escribe vive en quien lo usa, no aquí.
 */
export function PhraseField({
  label,
  value,
  onChange,
  minLength,
}: {
  label: string;
  value: string;
  onChange: (value: string) => void;
  /** Mínimo de caracteres que el núcleo exige a una frase nueva. */
  minLength?: number;
}) {
  return (
    <label>
      {label}
      <input
        type="password"
        value={value}
        onChange={(e) => onChange(e.target.value)}
        autoComplete="off"
        spellCheck={false}
        minLength={minLength}
        required
      />
    </label>
  );
}
