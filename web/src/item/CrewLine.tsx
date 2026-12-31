import { Fragment } from "react";
import type { Crew } from "../api/types";
import { Portrait } from "../factory/Portrait";
import { Icon } from "../ui/Icon";
import "./CrewLine.css";

/** Who does what, the first first, up to the user. A box holds what is done for each part. */
export function CrewLine({ legs }: { legs: Crew["legs"] }) {
  return (
    <div className="crewline">
      {legs.map(({ times, hands }, at) => {
        const people = hands.map(({ face, does }, place) => (
          <Fragment key={place}>
            {place > 0 && <Icon name="chevron" />}
            <span title={does}>
              <Portrait face={face} />
              {face.name}
            </span>
          </Fragment>
        ));
        return (
          <Fragment key={at}>
            {times === 0 ? (
              people
            ) : (
              <span className="crewline__each">
                <em>{times} ×</em>
                {people}
              </span>
            )}
            <Icon name="chevron" />
          </Fragment>
        );
      })}
      <span title="You look at everything, and choose what is redone">
        <Portrait face={{ face: "me", hue: 0 }} />
        You decide
      </span>
    </div>
  );
}
