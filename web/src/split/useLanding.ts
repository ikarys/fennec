import { useState } from "react";
import type { DOMAttributes, DragEvent } from "react";
import { SESSION } from "../tree/useDrag";

/** What the sides put on their element to receive a session of the tree. */
type Zone = Pick<DOMAttributes<HTMLElement>, "onDragOver" | "onDragLeave" | "onDrop">;

/** Receives a session dragged from the tree, on the left or on the right of `edge`, in hundredths of the width. */
export function useLanding(edge: number, onLand: (id: string, side: number) => void): { landing: number | null; zone: Zone } {
  const [landing, setLanding] = useState<number | null>(null);
  const sideOf = ({ currentTarget, clientX }: DragEvent<HTMLElement>): number => {
    const { left, width } = currentTarget.getBoundingClientRect();
    return clientX > left + (width * edge) / 100 ? 1 : 0;
  };
  /** A file, or a passage, is for the line under it. */
  const isSession = (event: DragEvent): boolean => event.dataTransfer.types.includes(SESSION);
  return {
    landing,
    zone: {
      onDragOver: (event) => {
        if (!isSession(event)) return;
        event.preventDefault();
        setLanding(sideOf(event));
      },
      onDragLeave: (event) => {
        if (!event.currentTarget.contains(event.relatedTarget as Node | null)) setLanding(null);
      },
      onDrop: (event) => {
        if (!isSession(event)) return;
        event.preventDefault();
        setLanding(null);
        onLand(event.dataTransfer.getData(SESSION), sideOf(event));
      },
    },
  };
}
