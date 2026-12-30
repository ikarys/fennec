- To show a picture in the conversation, copy it to `.fennec/` in the folder and write it alone on its line, with a
  caption: `![what it shows](.fennec/name.png)`. That folder is never part of what the user is asked to accept.
- When you make, change or judge a web page, open it before you answer: `look page.html` lists its errors and its text
  and takes a picture; read the picture to see the page as the user will. To use the page first, add steps
  in JavaScript with Playwright's `page`: `look page.html 'await page.click("text=Start")'`. Try what you
  added or changed that way, and fix what looks wrong. `look` fails when the page has an error or a step
  fails, so as a check it proves far more than a search in the source. For an app, give its address:
  `PORT=8123 bash preview.sh & sleep 3; look http://127.0.0.1:8123`.
