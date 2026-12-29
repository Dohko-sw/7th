import type { Right } from '../../store'

/** What a role may do, in the order the chief sets it, and a role's task. */
export const RIGHTS: { group: string; rights: { key: Right; title: string; about: string }[] }[] = [
  {
    group: 'Membres',
    rights: [
      { key: 'invite', title: 'Inviter', about: 'Faire entrer un joueur dans le groupe' },
      { key: 'exclude', title: 'Exclure', about: 'Renvoyer un membre de rang plus bas' },
      { key: 'roles', title: 'Donner les rôles', about: 'Jusqu’au rang sous le sien' },
      { key: 'name', title: 'Renommer', about: 'Changer le nom du groupe' },
    ],
  },
  {
    group: 'Argent',
    rights: [
      { key: 'see', title: 'Voir le compte', about: 'Le solde et les mouvements' },
      { key: 'spend', title: 'Se servir de l’argent', about: 'Retirer et faire des virements' },
      { key: 'base', title: 'Acheter et vendre la base', about: 'Avec le compte du groupe' },
    ],
  },
  {
    group: 'Base',
    rights: [
      { key: 'enter', title: 'Entrer', about: 'Passer la porte sans sonner' },
      { key: 'chest', title: 'Ouvrir le coffre', about: 'Le regarder et y ranger des affaires' },
      { key: 'take', title: 'Prendre dans le coffre', about: 'En sortir des affaires' },
    ],
  },
]

/** By rank, 1 the chief's. */
export const TASKS = [
  'Dirige le groupe et règle les rôles',
  'Remplace le chef et peut tout gérer',
  'Tient le compte et fait les virements',
  'S’occupe de la base et du coffre',
  'Fait entrer et sortir les membres',
  'Participe et se sert dans le coffre',
  'Vient d’arriver, à l’essai',
]
