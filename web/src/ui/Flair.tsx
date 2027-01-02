import type { ReactNode } from "react";
import type { Mark } from "../api/types";
import "./Flair.css";
import { Icon } from "./Icon";
import type { IconName } from "./Icon";
import signs from "./signs.svg";

/** Props for {@link Flair}. */
export interface FlairProps {
  hue: Mark["hue"] | "you";
  children: ReactNode;
}

/** Something drawn beside words that say it all. Only some themes show it, but for the picture of a project. */
export function Flair({ hue, children }: FlairProps) {
  return (
    <span className="flair" data-hue={hue} aria-hidden="true">
      {children}
    </span>
  );
}

/** A small coloured drawing before some words. */
export function FlairIcon({ hue, name }: { hue: FlairProps["hue"]; name: IconName }) {
  return (
    <Flair hue={hue}>
      <Icon name={name} />
    </Flair>
  );
}

/** The picture of a project, in every theme: it is what tells one from another at a glance. */
export function ProjectMark({ mark: { sign, hue } }: { mark: Mark }) {
  return (
    <Flair hue={hue}>
      <svg className="mark">
        <use href={`${signs}#${sign}`} />
      </svg>
    </Flair>
  );
}
