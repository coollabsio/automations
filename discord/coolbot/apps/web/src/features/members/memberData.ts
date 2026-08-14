import type { DataPoint } from '../stats/statsTypes'

const day = 24 * 60 * 60 * 1000
const today = new Date()
today.setHours(0, 0, 0, 0)

const activity = Array.from({ length: 90 }, (_, index) => {
  const joins = 118 + (index * 17 % 61) + Math.round(Math.sin(index / 4) * 18)
  const leaves = 72 + (index * 13 % 43) + Math.round(Math.cos(index / 5) * 11)
  return { timestamp: today.getTime() - (89 - index) * day, joins, leaves }
})

let memberTotal = 125_764

export const memberCount: DataPoint[] = activity.map((point) => {
  memberTotal += point.joins - point.leaves
  return { timestamp: point.timestamp, value: memberTotal }
})

export const memberJoins: DataPoint[] = activity.map((point) => ({ timestamp: point.timestamp, value: point.joins }))
export const memberLeaves: DataPoint[] = activity.map((point) => ({ timestamp: point.timestamp, value: point.leaves }))
export const memberGrowth: DataPoint[] = activity.map((point) => ({ timestamp: point.timestamp, value: point.joins - point.leaves }))
