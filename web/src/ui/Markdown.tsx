import { createContext, memo, useContext } from "react";
import ReactMarkdown from "react-markdown";
import type { Components } from "react-markdown";
import remarkGfm from "remark-gfm";
import { CodeBlock } from "./CodeBlock";
import { Icon } from "./Icon";
import { Picture } from "./Picture";
import "./Markdown.css";

/** Where the files of a conversation are, and how to show one beside it. */
export interface Files {
  url: string;
  /** Changes when they do: a file that was made again is read again. */
  version: number;
  show: (path: string) => void;
  /** Pictures are in the text. Otherwise each one is a link that shows it beside. */
  pictures: boolean;
}

/** The files the Markdown below it can speak of; without it, their names stay plain. */
export const FilesContext = createContext<Files | null>(null);

/** Gives the address of a file from its path. A picture that was made again has another one: the old one is not shown for it. */
export function useFileAddress(): (path: string) => string {
  const files = useContext(FilesContext);
  return (path) => `${files?.url ?? ""}${path.split("/").map(encodeURIComponent).join("/")}?v=${files?.version ?? 0}`;
}

/** Files that are shown beside the conversation rather than opened, and the folders of the mock-ups. */
const SHOWN = /(\.html?|\.md|(^|\/)preview\.sh|^\.fennec\/mockups\/[^/]+)([?#].*)?$/i;

/** A path in the folder, as an agent writes it; `null` for an address of the web. */
function own(address: string): string | null {
  return /^([a-z][a-z+.-]*:|\/\/)/i.test(address) ? null : address.replace(/^(\/work\/|\.\/|\/)/, "").replace(/\/$/, "");
}

/** A link of the text: the web in a new tab, a file of the conversation beside it. */
function Link({ href = "", children }: { href?: string; children?: React.ReactNode }) {
  const files = useContext(FilesContext);
  const path = own(href);
  if (path === null) {
    return (
      <a href={href} target="_blank" rel="noopener noreferrer">
        {children}
      </a>
    );
  }
  if (files === null || !SHOWN.test(path)) return <>{children}</>;
  return (
    <button type="button" className="markdown__link" onClick={() => files.show(decodeURI(path))}>
      {children}
    </button>
  );
}

/** A picture of the conversation. One from the web is only named: loading it would tell others what is read. */
function Image({ src = "", alt = "" }: { src?: string; alt?: string }) {
  const files = useContext(FilesContext);
  const path = own(src);
  if (path === null || files === null) return <Link href={src}>{alt || src}</Link>;
  if (files.pictures) return <Picture url={files.url + path} caption={alt} />;
  return (
    <button type="button" className="markdown__link" onClick={() => files.show(decodeURI(path))}>
      <Icon name="picture" /> {alt || path}
    </button>
  );
}

const COMPONENTS: Components = {
  a: ({ href, children }) => <Link href={href}>{children}</Link>,
  img: ({ src, alt }) => <Image src={typeof src === "string" ? src : ""} alt={alt} />,
  pre: ({ children }) => <CodeBlock>{children}</CodeBlock>,
  table: ({ children }) => (
    <div className="markdown__table">
      <table>{children}</table>
    </div>
  ),
};

/** Props for {@link Markdown}. */
export interface MarkdownProps {
  text: string;
  /** A few words in a line of ours: no paragraph around. */
  inline?: boolean;
}

/** Text written by an agent. Reading it is slow: it is only done again when the text changes. */
export const Markdown = memo(function Markdown({ text, inline = false }: MarkdownProps) {
  const body = (
    <ReactMarkdown
      remarkPlugins={[remarkGfm]}
      components={COMPONENTS}
      allowedElements={inline ? ["code", "strong", "em", "del", "a"] : undefined}
      unwrapDisallowed={inline}
    >
      {text}
    </ReactMarkdown>
  );
  return inline ? <span className="markdown">{body}</span> : <div className="markdown markdown--block">{body}</div>;
});
