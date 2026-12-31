import { Fragment, useState } from "react";
import type { Card, Pile } from "../api/factory-types";
import { Icon } from "../ui/Icon";
import { age } from "../ui/text";
import { LineActs, LineState } from "./LineParts";
import type { LineHandlers } from "./LineParts";
import { Portrait } from "./Portrait";
import "./Columns.css";

/** Props for {@link Columns}. */
export interface ColumnsProps extends LineHandlers {
  columns: Pile[];
  onDrop: (card: Card, pile: Pile, from: Element) => void;
  onTakers: (pile: Pile | null, from: Element) => void;
}

/** The tasks in columns, where a card may be dropped as the server says. */
export function Columns({ columns, onDrop, onTakers, onOpen, onAct, onTick }: ColumnsProps) {
  const [held, setHeld] = useState<Card | null>(null);
  const [over, setOver] = useState<string | null>(null);
  return (
    <div className="columns">
      {columns.map((pile) => {
        const takes = held?.to.includes(pile.key) ?? false;
        return (
        <Fragment key={pile.key}>
          {pile.asks && (
            <button
              type="button"
              className="columns__add"
              title="Add a column"
              aria-label="Add a column"
              // The button is as high as the columns: the menu opens beside its drawing.
              onClick={(event) => onTakers(null, event.currentTarget.firstElementChild ?? event.currentTarget)}
            >
              <Icon name="plus" />
            </button>
          )}
          <section
            className={`column${pile.calls ? " column--you" : ""}${takes ? " column--open" : ""}${over === pile.key ? " column--over" : ""}`}
            data-column={pile.key}
            aria-label={pile.name}
            onDragOver={(event) => {
              if (!takes) return;
              event.preventDefault();
              setOver(pile.key);
            }}
            onDragLeave={(event) => {
              // Going over what is inside is not leaving.
              if (!event.currentTarget.contains(event.relatedTarget as Node | null)) setOver(null);
            }}
            onDrop={(event) => {
              if (held === null || !takes) return;
              event.preventDefault();
              onDrop(held, pile, event.currentTarget.firstElementChild ?? event.currentTarget);
              setHeld(null);
              setOver(null);
            }}
          >
            <header className="column__head">
              {pile.takers.length > 0 && (
                <span className="column__who">
                  {pile.takers.map((face, index) => (
                    <Portrait key={`${face.id}-${index}`} face={face} />
                  ))}
                </span>
              )}
              <span>{pile.name}</span>
              <small>{pile.cards.length || ""}</small>
              {pile.own && (
                <button
                  type="button"
                  className="act"
                  title="Change who takes what is dropped here"
                  aria-label="Change who takes what is dropped here"
                  onClick={(event) => onTakers(pile, event.currentTarget)}
                >
                  <Icon name="edit" />
                </button>
              )}
            </header>
            <ul>
              {pile.cards.length > 0 ? (
                pile.cards.map((card) => (
                  <Ticket
                    key={card.task || card.id}
                    card={card}
                    held={held}
                    onOpen={onOpen}
                    onAct={onAct}
                    onTick={onTick}
                    onHold={() => setHeld(card)}
                    onRelease={() => {
                      setHeld(null);
                      setOver(null);
                    }}
                  />
                ))
              ) : (
                <li className="column__empty">{pile.hint}</li>
              )}
            </ul>
          </section>
        </Fragment>
        );
      })}
    </div>
  );
}

/** Props for {@link Ticket}. */
export interface TicketProps {
  card: Card;
  held: Card | null;
  onOpen: LineHandlers["onOpen"];
  onAct: LineHandlers["onAct"];
  onTick: LineHandlers["onTick"];
  onHold: () => void;
  onRelease: () => void;
}

/** One card in a column: what opens it, where it stands, and what can be done. */
function Ticket({ card, held, onOpen, onAct, onTick, onHold, onRelease }: TicketProps) {
  const isHeld = held !== null && (held.task || held.id) === (card.task || card.id);
  const showState = !card.done && (card.sign !== null || card.tone !== null);
  const foot = [card.project, card.flow, (card.since || card.at) > 0 ? age(card.since || card.at) : ""]
    .filter(Boolean)
    .join(", ");
  return (
    <li
      className={`ticket${card.calls ? " ticket--needs" : card.done ? " ticket--done" : " ticket--calm"}${isHeld ? " ticket--held" : ""}`}
      draggable={card.to.length > 0}
      onDragStart={(event) => {
        // Firefox drags nothing without a content.
        event.dataTransfer.setData("text/plain", card.title);
        onHold();
      }}
      onDragEnd={onRelease}
    >
      <button type="button" className="ticket__open" onClick={() => onOpen(card)}>
        <span className="ticket__title">{card.title}</span>
        {showState && <LineState line={card} />}
        <span className="ticket__foot">{foot}</span>
      </button>
      <span className="ticket__acts">
        <LineActs line={card} onAct={onAct} onTick={onTick} ticks />
      </span>
    </li>
  );
}
