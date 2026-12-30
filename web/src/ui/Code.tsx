import { useMemo } from "react";
import { coloured } from "./languages";
import "./Code.css";

/** Props for {@link Code}. */
export interface CodeProps {
  text: string;
  /** As written after the three quotes of a block. Unknown or "", the code is in one colour. */
  language: string;
}

/** Code on black, whatever the theme, its words coloured by what they are. */
export function Code({ text, language }: CodeProps) {
  const html = useMemo(() => coloured(text, language), [text, language]);
  return <pre className="code">{html === null ? <code>{text}</code> : <code dangerouslySetInnerHTML={{ __html: html }} />}</pre>;
}
