import { useEffect, type RefObject } from 'react'

export function useCloseDropdowns(first: RefObject<HTMLDetailsElement | null>, second?: RefObject<HTMLDetailsElement | null>) {
  useEffect(() => {
    function closeOnOutsideClick(event: PointerEvent) {
      const target = event.target as Node
      if (first.current?.contains(target)) {
        second?.current?.removeAttribute('open')
        return
      }
      if (second?.current?.contains(target)) {
        first.current?.removeAttribute('open')
        return
      }
      first.current?.removeAttribute('open')
      second?.current?.removeAttribute('open')
    }

    document.addEventListener('pointerdown', closeOnOutsideClick)
    return () => document.removeEventListener('pointerdown', closeOnOutsideClick)
  }, [first, second])
}
