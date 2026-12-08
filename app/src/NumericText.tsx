import { useState } from "react";

export function NumericText({ text, className }: { text: string; className?: string }) {
  const [previous, setPrevious] = useState(text);
  const [down, setDown] = useState(true);
  if (previous !== text) {
    setDown(valueOf(text) < valueOf(previous));
    setPrevious(text);
  }
  const characters = [...text];
  return (
    <span className={className ? `numeric-text ${className}` : "numeric-text"} role="img" aria-label={text}>
      {characters.map((character, i) => {
        const place = characters.length - i;
        return /\d/.test(character) ? (
          <Digit key={place} digit={character} down={down} />
        ) : (
          <span key={`${place}${character}`} aria-hidden="true">
            {character}
          </span>
        );
      })}
    </span>
  );
}

function Digit({ digit, down }: { digit: string; down: boolean }) {
  const [shown, setShown] = useState({ digit, leaving: null as string | null, turn: 0, down });
  if (shown.digit !== digit) {
    setShown({ digit, leaving: shown.digit, turn: shown.turn + 1, down });
  }
  const way = shown.down ? "down" : "up";
  return (
    <span className="numeric-digit" aria-hidden="true">
      {shown.leaving !== null && (
        <span
          key={`out${shown.turn}`}
          className={`numeric-leaving ${way}`}
          onAnimationEnd={() => setShown((now) => (now.turn === shown.turn ? { ...now, leaving: null } : now))}
        >
          {shown.leaving}
        </span>
      )}
      <span key={`in${shown.turn}`} className={shown.turn > 0 ? `numeric-arriving ${way}` : undefined}>
        {shown.digit}
      </span>
    </span>
  );
}

function valueOf(text: string): number {
  return Number(text.replace(/\D/g, "") || 0);
}
