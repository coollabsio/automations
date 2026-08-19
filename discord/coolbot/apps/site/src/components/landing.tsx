import { useEffect, useRef, useState, type ComponentType, type ReactNode } from 'react';
import { ChartBarTrendUp, CheckCircle, EnvelopeRight, Lock, MessageText, ShieldCheck } from 'reicon-react';

type IconComponent = ComponentType<{ className?: string; weight?: 'Filled' }>;

type Circle = {
  x: number;
  y: number;
  translateX: number;
  translateY: number;
  size: number;
  alpha: number;
  targetAlpha: number;
  dx: number;
  dy: number;
  magnetism: number;
};

export function Particles({ className = '', quantity = 50, color = '#8b73ff' }: { className?: string; quantity?: number; color?: string }) {
  const canvasRef = useRef<HTMLCanvasElement>(null);
  const containerRef = useRef<HTMLDivElement>(null);
  const circles = useRef<Circle[]>([]);
  const mouse = useRef({ x: 0, y: 0 });
  const frame = useRef(0);
  const [pointer, setPointer] = useState({ x: 0, y: 0 });
  useEffect(() => {
    const move = (event: MouseEvent) => setPointer({ x: event.clientX, y: event.clientY });
    window.addEventListener('mousemove', move);
    return () => window.removeEventListener('mousemove', move);
  }, []);

  useEffect(() => {
    const canvas = canvasRef.current;
    const container = containerRef.current;
    const context = canvas?.getContext('2d');
    if (!canvas || !container || !context) return;
    const rgb = color.replace('#', '').match(/.{2}/g)?.map((part) => Number.parseInt(part, 16)) ?? [139, 115, 255];
    const dpr = window.devicePixelRatio || 1;
    const resize = () => {
      const width = container.offsetWidth;
      const height = container.offsetHeight;
      if (!width || !height) return;
      canvas.width = width * dpr;
      canvas.height = height * dpr;
      canvas.style.width = `${width}px`;
      canvas.style.height = `${height}px`;
      context.setTransform(dpr, 0, 0, dpr, 0, 0);
      circles.current = Array.from({ length: quantity }, () => ({
        x: Math.random() * width,
        y: Math.random() * height,
        translateX: 0,
        translateY: 0,
        size: Math.random() * 1.5 + 0.5,
        alpha: Math.random() * 0.35 + 0.12,
        targetAlpha: Math.random() * 0.35 + 0.12,
        dx: (Math.random() - 0.5) * 0.18,
        dy: (Math.random() - 0.5) * 0.18,
        magnetism: Math.random() * 3 + 0.5,
      }));
    };
    const draw = () => {
      const width = container.offsetWidth;
      const height = container.offsetHeight;
      context.clearRect(0, 0, width, height);
      for (const circle of circles.current) {
        circle.x += circle.dx;
        circle.y += circle.dy;
        circle.translateX += (mouse.current.x / (45 / circle.magnetism) - circle.translateX) / 55;
        circle.translateY += (mouse.current.y / (45 / circle.magnetism) - circle.translateY) / 55;
        if (circle.x < 0) circle.x = width;
        if (circle.x > width) circle.x = 0;
        if (circle.y < 0) circle.y = height;
        if (circle.y > height) circle.y = 0;
        context.beginPath();
        context.arc(circle.x + circle.translateX, circle.y + circle.translateY, circle.size, 0, Math.PI * 2);
        context.fillStyle = `rgba(${rgb.join(',')},${circle.alpha})`;
        context.fill();
      }
      frame.current = requestAnimationFrame(draw);
    };
    resize();
    draw();
    const observer = new ResizeObserver(resize);
    observer.observe(container);
    return () => {
      cancelAnimationFrame(frame.current);
      observer.disconnect();
    };
  }, [quantity, color]);

  useEffect(() => {
    const rect = canvasRef.current?.getBoundingClientRect();
    if (!rect) return;
    mouse.current = { x: pointer.x - rect.left - rect.width / 2, y: pointer.y - rect.top - rect.height / 2 };
  }, [pointer]);

  return <div ref={containerRef} className={className} aria-hidden><canvas ref={canvasRef} /></div>;
}

export function Spotlight({ className = '', children }: { className?: string; children: ReactNode }) {
  const ref = useRef<HTMLDivElement>(null);
  useEffect(() => {
    const move = (event: PointerEvent) => {
      const element = ref.current;
      if (!element) return;
      for (const child of Array.from(element.children) as HTMLElement[]) {
        const rect = child.getBoundingClientRect();
        child.style.setProperty('--mouse-x', `${event.clientX - rect.left}px`);
        child.style.setProperty('--mouse-y', `${event.clientY - rect.top}px`);
      }
    };
    document.addEventListener('pointermove', move);
    return () => document.removeEventListener('pointermove', move);
  }, []);
  return <div ref={ref} className={className}>{children}</div>;
}

export function Section({ eyebrow, icon: Icon, title, description, children, className = '' }: {
  eyebrow: string;
  icon: IconComponent;
  title: ReactNode;
  description: ReactNode;
  children: ReactNode;
  className?: string;
}) {
  return (
    <section className={`pt-8 sm:pt-10 ${className}`}>
      <div data-cool-docs className="overflow-hidden rounded-2xl border border-fd-border bg-fd-background/70 shadow-sm">
        <div className="section-header flex items-center gap-2 border-b border-fd-border px-5 py-3 text-sm font-semibold text-fd-foreground">
          <Icon className="size-4 shrink-0 text-fd-primary" weight="Filled" />
          <span>{eyebrow}</span>
        </div>
        <div className="p-6 sm:p-8 lg:p-10">
          <h2 className="max-w-3xl text-pretty text-[1.75rem] font-bold leading-[1.12] tracking-tight sm:text-[2.125rem]">{title}</h2>
          <p className="mt-3.5 max-w-4xl text-pretty text-base leading-7 text-fd-muted-foreground">{description}</p>
          <div className="mt-8">{children}</div>
        </div>
      </div>
    </section>
  );
}

const features = [
  { icon: MessageText, title: 'Structured support workflows', description: 'Keep support posts organized with initialization, tags, solved states, reminders, and automatic closure.' },
  { icon: ShieldCheck, title: 'Community moderation', description: 'Handle verification, honeypot protection, automated rules, sensitive-information alerts, and member safety.' },
  { icon: EnvelopeRight, title: 'Private modmail', description: 'Give members a private path to the moderation team without exposing which moderator responds.' },
  { icon: CheckCircle, title: 'Roles and onboarding', description: 'Guide new members through verification, onboarding, and product-specific access from inside Discord.' },
  { icon: Lock, title: 'Built for one community', description: 'Every workflow is designed around the real structure and operational needs of the coolLabs server.' },
  { icon: ChartBarTrendUp, title: 'Live operations dashboard', description: 'Watch support activity, bot health, workflows, members, logs, and moderation events in real time.' },
];

export function FeatureGrid() {
  return (
    <Spotlight className="grid gap-4 sm:grid-cols-2 lg:grid-cols-3">
      {features.map(({ icon: Icon, title, description }) => (
        <article key={title} className="glow-card group relative overflow-hidden rounded-2xl border border-fd-border bg-fd-background/70 p-6 shadow-sm transition duration-200 hover:-translate-y-0.5">
          <div className="relative z-10">
            <div className="grid size-11 place-items-center rounded-xl border border-fd-border bg-fd-card text-fd-primary shadow-sm">
              <Icon className="size-5" weight="Filled" />
            </div>
            <h3 className="mt-6 text-base font-semibold">{title}</h3>
            <p className="mt-1.5 text-sm leading-6 text-fd-muted-foreground">{description}</p>
          </div>
        </article>
      ))}
    </Spotlight>
  );
}

export function DashboardPreview() {
  return (
    <Spotlight className="relative z-10 mx-auto mt-10 max-w-4xl sm:mt-14">
      <div className="glow-card glow-card--subtle relative overflow-hidden rounded-2xl bg-fd-card" style={{ boxShadow: '0 12px 30px -14px rgb(0 0 0 / 0.3)' }}>
        <img
          src="/images/coolbot-dashboard.jpg"
          alt="Coolbot dashboard showing member verification attempts"
          width="1568"
          height="882"
          className="block aspect-[16/9] w-full object-cover"
          decoding="async"
        />
      </div>
    </Spotlight>
  );
}
