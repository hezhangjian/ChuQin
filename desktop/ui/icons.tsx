import {Canvas, Path2D, token} from 'nsh';

const paths = {
  archive: 'M4 4h16v4H4Z M5 8v12h14V8 M9 12h6',
  arrowRight: 'M5 12h14 M13 6l6 6-6 6',
  calendar: 'M4 5h16v16H4Z M4 10h16 M8 3v4 M16 3v4 M8 14h3 M8 17h6',
  chats: 'M21 11a8 8 0 0 1-8 8H8l-5 3 1-6a8 8 0 1 1 17-5Z',
  check: 'M5 12l4 4L19 6',
  chevron: 'M9 5l7 7-7 7',
  clock: 'M12 6v6l4 2 M21 12a9 9 0 1 1-18 0 9 9 0 0 1 18 0',
  close: 'M6 6l12 12 M18 6 6 18',
  copy: 'M8 8h12v13H8Z M16 8V3H3v13h5',
  down: 'M5 9l7 7 7-7',
  edit: 'M4 20h5L21 8l-5-5L4 15Z M13 6l5 5',
  export: 'M12 15V3 M7 8l5-5 5 5 M4 13v8h16v-8',
  folder: 'M3 7h6l2-3h9v16H3Z',
  inbox: 'M4 5h16l2 9v5H2v-5Z M2 14h6l2 3h4l2-3h6',
  more: 'M5 12h.1 M12 12h.1 M19 12h.1',
  panel: 'M3 4h18v16H3Z M9 4v16',
  pin: 'M9 3h6l-1 6 4 4H6l4-4Z M12 13v8',
  plus: 'M12 5v14 M5 12h14',
  refresh: 'M20 11a8 8 0 0 0-14.5-4.5L3 9 M3 4v5h5 M4 13a8 8 0 0 0 14.5 4.5L21 15 M21 20v-5h-5',
  search: 'M15 15l6 6 M17 10a7 7 0 1 1-14 0 7 7 0 0 1 14 0',
  send: 'M12 20V4 M5 11l7-7 7 7',
  settings:
    'M12 3v3 M12 18v3 M3 12h3 M18 12h3 M5.6 5.6l2.1 2.1 M16.3 16.3l2.1 2.1 M5.6 18.4l2.1-2.1 M16.3 7.7l2.1-2.1 M18 12a6 6 0 1 1-12 0 6 6 0 0 1 12 0 M14 12a2 2 0 1 1-4 0 2 2 0 0 1 4 0',
  star: 'M12 3l2.9 5.9 6.5.9-4.7 4.6 1.1 6.5L12 17.8 6.2 20.9l1.1-6.5L2.6 9.8l6.5-.9Z',
  stop: 'M6 6h12v12H6Z',
  sun: 'M12 7a5 5 0 1 1 0 10 5 5 0 0 1 0-10 M12 2v2 M12 20v2 M4.9 4.9l1.4 1.4 M17.7 17.7l1.4 1.4 M2 12h2 M20 12h2 M4.9 19.1l1.4-1.4 M17.7 6.3l1.4-1.4',
  todos: 'M9 6h12 M9 12h12 M9 18h12 M3 6l1.8 1.8L8 4.6 M3 12l1.8 1.8L8 10.6 M3.5 16.5h3v3h-3Z',
  trash: 'M4 7h16 M9 7V4h6v3 M6 7l1 13h10l1-13 M10 11v6 M14 11v6',
};

export type IconName = keyof typeof paths;

export function Icon(props: {active?: boolean; filled?: boolean; inverse?: boolean; name: IconName; size?: number}) {
  return (
    <Canvas
      style={{width: props.size ?? 18, height: props.size ?? 18, pointerEvents: 'none'}}
      draw={(cx, size) => {
        cx.scale(size.width / 24, size.height / 24);
        const color = token(props.inverse ? 'primary-foreground' : props.active ? 'primary' : 'muted-foreground');
        cx.strokeStyle = color;
        cx.lineWidth = 1.75;
        cx.lineCap = 'round';
        cx.lineJoin = 'round';
        const path = new Path2D(paths[props.name]);
        if (props.filled) {
          cx.fillStyle = color;
          cx.fill(path);
        }
        cx.stroke(path);
      }}
    />
  );
}
