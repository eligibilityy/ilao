const DIGITS = [0, 1, 2, 3, 4, 5, 6, 7, 8, 9];

/** Text whose digits roll to their new value when it changes, like SwiftUI's numeric text. */
export function NumericText({ text, className }: { text: string; className?: string }) {
  const characters = [...text];
  return (
    <span className={className ? `numeric-text ${className}` : "numeric-text"} role="img" aria-label={text}>
      {characters.map((character, i) => {
        const place = characters.length - i;
        return /\d/.test(character) ? (
          <span key={place} className="numeric-digit" aria-hidden="true">
            <span className="numeric-reel" style={{ transform: `translateY(${-Number(character) * 10}%)` }}>
              {DIGITS.map((digit) => (
                <span key={digit}>{digit}</span>
              ))}
            </span>
          </span>
        ) : (
          <span key={`${place}${character}`} aria-hidden="true">
            {character}
          </span>
        );
      })}
    </span>
  );
}
