import { commands } from './bindings'

export async function readTrafficHistory(name: string): Promise<unknown> {
  return commands.readTrafficHistory(name)
}
