import type { ReactNode } from "react";
import { Icon } from "./Icon";
import type { IconName } from "./Icon";
import "./Card.css";

/** Props for {@link Card}. */
export interface CardProps {
  icon: IconName;
  title: string;
  /** Said on the right of the title. */
  aside?: ReactNode;
  /** It waits for the user: its edge says so. */
  calls?: boolean;
  /** It shows many things at once: it takes more room, and its decision stays in sight. */
  wide?: boolean;
  children: ReactNode;
  /** The decision, at the bottom. */
  footer?: ReactNode;
}

/** A block of a session, set apart from the page: what it is about, what to look at, what to press. */
export function Card({ icon, title, aside, calls = false, wide = false, children, footer }: CardProps) {
  return (
    <section className={["card", calls && "card--calls", wide && "card--wide"].filter(Boolean).join(" ")} aria-label={title}>
      <header className="card__head">
        <Icon name={icon} />
        <h2 className="card__title">{title}</h2>
        {aside}
      </header>
      <div className="card__body">{children}</div>
      {footer !== undefined && <footer className="card__foot">{footer}</footer>}
    </section>
  );
}

/** Props for {@link CardPart}. */
export interface CardPartProps {
  title: string;
  /** Said after the title, fainter. */
  note?: string;
  /** Something to press, on the right. */
  action?: ReactNode;
  children?: ReactNode;
}

/** A part of a card, under its own small title. */
export function CardPart({ title, note, action, children }: CardPartProps) {
  return (
    <section className="card__part">
      <h3 className="card__label">
        {title}
        {note !== undefined && <span className="card__note">{note}</span>}
        {action !== undefined && <span className="card__action">{action}</span>}
      </h3>
      {children}
    </section>
  );
}
